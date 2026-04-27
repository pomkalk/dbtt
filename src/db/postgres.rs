use sqlx::{
    Connection as _, Row,
    postgres::{PgConnectOptions, PgConnection},
};

use crate::{
    connections::Connection,
    db::{
        DatabaseDriver, DatabaseEntity, DatabaseEntityKind, TableColumn, TableData, TableIndex,
        TableInfoItem, TableProperties,
    },
};

pub struct PostgresDriver;

impl DatabaseDriver for PostgresDriver {
    fn test_connection<'a>(&'a self, connection: &'a Connection) -> super::DriverFuture<'a> {
        Box::pin(async move {
            let mut options = PgConnectOptions::new()
                .host(connection.host.as_deref().unwrap_or("localhost"))
                .port(connection.port.unwrap_or(5432))
                .username(connection.user.as_deref().unwrap_or(""))
                .database(connection.database.as_deref().unwrap_or(""));

            if let Some(password) = connection.password.as_deref() {
                options = options.password(password);
            }

            let mut connection = PgConnection::connect_with(&options)
                .await
                .map_err(|error| error.to_string())?;
            connection.ping().await.map_err(|error| error.to_string())?;
            connection.close().await.map_err(|error| error.to_string())
        })
    }

    fn list_databases<'a>(
        &'a self,
        connection: &'a Connection,
    ) -> super::MetadataFuture<'a, Vec<String>> {
        Box::pin(async move {
            let mut connection = connect(connection, connection.database.as_deref()).await?;
            let databases = sqlx::query_as::<_, (String,)>(
                "SELECT datname FROM pg_database WHERE datistemplate = false ORDER BY datname",
            )
            .fetch_all(&mut connection)
            .await
            .map_err(|error| error.to_string())?
            .into_iter()
            .map(|row| row.0)
            .collect();
            connection
                .close()
                .await
                .map_err(|error| error.to_string())?;
            Ok(databases)
        })
    }

    fn list_entities<'a>(
        &'a self,
        connection: &'a Connection,
        database: &'a str,
    ) -> super::MetadataFuture<'a, Vec<DatabaseEntity>> {
        Box::pin(async move {
            let mut connection = connect(connection, Some(database)).await?;
            let entities = sqlx::query_as::<_, (String, String)>(
                "SELECT table_name, table_type FROM information_schema.tables \
                 WHERE table_schema = 'public' AND table_type IN ('BASE TABLE', 'VIEW') \
                 ORDER BY table_type, table_name",
            )
            .fetch_all(&mut connection)
            .await
            .map_err(|error| error.to_string())?
            .into_iter()
            .map(|(name, kind)| DatabaseEntity {
                name,
                kind: if kind == "VIEW" {
                    DatabaseEntityKind::View
                } else {
                    DatabaseEntityKind::Table
                },
            })
            .collect();
            connection
                .close()
                .await
                .map_err(|error| error.to_string())?;
            Ok(entities)
        })
    }

    fn table_properties<'a>(
        &'a self,
        connection: &'a Connection,
        database: &'a str,
        entity: &'a DatabaseEntity,
    ) -> super::MetadataFuture<'a, TableProperties> {
        Box::pin(async move {
            let mut connection = connect(connection, Some(database)).await?;
            let columns = sqlx::query_as::<_, (String, String, String, Option<String>, bool)>(
                "SELECT c.column_name, c.data_type, c.is_nullable, c.column_default, \
                 EXISTS ( \
                    SELECT 1 FROM information_schema.table_constraints tc \
                    JOIN information_schema.key_column_usage kcu \
                      ON tc.constraint_name = kcu.constraint_name \
                     AND tc.table_schema = kcu.table_schema \
                    WHERE tc.constraint_type = 'PRIMARY KEY' \
                      AND tc.table_schema = c.table_schema \
                      AND tc.table_name = c.table_name \
                      AND kcu.column_name = c.column_name \
                 ) AS is_primary_key \
                 FROM information_schema.columns c \
                 WHERE c.table_schema = 'public' AND c.table_name = $1 \
                 ORDER BY c.ordinal_position",
            )
            .bind(&entity.name)
            .fetch_all(&mut connection)
            .await
            .map_err(|error| error.to_string())?
            .into_iter()
            .map(
                |(name, data_type, is_nullable, default_value, primary_key)| TableColumn {
                    name,
                    data_type,
                    nullable: is_nullable == "YES",
                    default_value,
                    primary_key,
                },
            )
            .collect::<Vec<_>>();

            let indexes = sqlx::query_as::<_, (String, String)>(
                "SELECT indexname, indexdef FROM pg_indexes \
                 WHERE schemaname = 'public' AND tablename = $1 \
                 ORDER BY indexname",
            )
            .bind(&entity.name)
            .fetch_all(&mut connection)
            .await
            .map_err(|error| error.to_string())?
            .into_iter()
            .map(|(name, definition)| TableIndex {
                unique: definition.to_lowercase().contains("unique index"),
                name,
                columns: Vec::new(),
                definition: Some(definition),
            })
            .collect::<Vec<_>>();

            let table_info = sqlx::query_as::<_, (String, Option<i64>)>(
                "SELECT t.table_type, c.reltuples::bigint \
                 FROM information_schema.tables t \
                 LEFT JOIN pg_class c ON c.relname = t.table_name \
                 WHERE t.table_schema = 'public' AND t.table_name = $1",
            )
            .bind(&entity.name)
            .fetch_optional(&mut connection)
            .await
            .map_err(|error| error.to_string())?;
            connection
                .close()
                .await
                .map_err(|error| error.to_string())?;

            let mut info = vec![
                TableInfoItem {
                    label: "Database".to_string(),
                    value: database.to_string(),
                },
                TableInfoItem {
                    label: "Schema".to_string(),
                    value: "public".to_string(),
                },
                TableInfoItem {
                    label: "Name".to_string(),
                    value: entity.name.clone(),
                },
                TableInfoItem {
                    label: "Kind".to_string(),
                    value: entity.kind.label().to_string(),
                },
            ];
            if let Some((table_type, rows)) = table_info {
                info.extend([
                    TableInfoItem {
                        label: "Table type".to_string(),
                        value: table_type,
                    },
                    TableInfoItem {
                        label: "Rows estimate".to_string(),
                        value: rows
                            .map(|rows| rows.to_string())
                            .unwrap_or_else(|| "-".to_string()),
                    },
                ]);
            }

            Ok(TableProperties {
                columns,
                indexes,
                info,
            })
        })
    }

    fn table_data<'a>(
        &'a self,
        connection: &'a Connection,
        database: &'a str,
        entity: &'a DatabaseEntity,
        columns: &'a [TableColumn],
        limit: usize,
        offset: usize,
        filter: &'a str,
        sort: &'a str,
    ) -> super::MetadataFuture<'a, TableData> {
        Box::pin(async move {
            if columns.is_empty() {
                return Ok(TableData {
                    columns: Vec::new(),
                    rows: Vec::new(),
                    limit,
                    offset,
                });
            }

            let mut connection = connect(connection, Some(database)).await?;
            let select_columns = columns
                .iter()
                .map(|column| {
                    let column_name = quote_identifier(&column.name);
                    format!("{column_name}::text AS {column_name}")
                })
                .collect::<Vec<_>>()
                .join(", ");
            let mut sql = format!(
                "SELECT {select_columns} FROM {}",
                quote_identifier(&entity.name)
            );
            append_filter_sort_limit(&mut sql, filter, sort, limit, offset);
            let rows = sqlx::query(&sql)
                .fetch_all(&mut connection)
                .await
                .map_err(|error| error.to_string())?
                .into_iter()
                .map(|row| {
                    (0..columns.len())
                        .map(|index| {
                            row.try_get::<Option<String>, _>(index)
                                .ok()
                                .flatten()
                                .unwrap_or_else(|| "[NULL]".to_string())
                        })
                        .collect::<Vec<_>>()
                })
                .collect::<Vec<_>>();
            connection
                .close()
                .await
                .map_err(|error| error.to_string())?;

            Ok(TableData {
                columns: columns.iter().map(|column| column.name.clone()).collect(),
                rows,
                limit,
                offset,
            })
        })
    }

    fn table_count<'a>(
        &'a self,
        connection: &'a Connection,
        database: &'a str,
        entity: &'a DatabaseEntity,
        filter: &'a str,
    ) -> super::MetadataFuture<'a, usize> {
        Box::pin(async move {
            let mut connection = connect(connection, Some(database)).await?;
            let mut sql = format!(
                "SELECT COUNT(*)::bigint FROM {}",
                quote_identifier(&entity.name)
            );
            append_filter(&mut sql, filter);
            let count = sqlx::query_as::<_, (i64,)>(&sql)
                .fetch_one(&mut connection)
                .await
                .map_err(|error| error.to_string())?
                .0
                .max(0) as usize;
            connection
                .close()
                .await
                .map_err(|error| error.to_string())?;
            Ok(count)
        })
    }

    fn execute_queries<'a>(
        &'a self,
        connection: &'a Connection,
        database: &'a str,
        queries: &'a [String],
    ) -> super::DriverFuture<'a> {
        Box::pin(async move {
            let mut connection = connect(connection, Some(database)).await?;
            for query in queries {
                sqlx::query(query)
                    .execute(&mut connection)
                    .await
                    .map_err(|error| error.to_string())?;
            }
            connection.close().await.map_err(|error| error.to_string())
        })
    }
}

fn quote_identifier(value: &str) -> String {
    format!("\"{}\"", value.replace('"', "\"\""))
}

fn append_filter_sort_limit(
    sql: &mut String,
    filter: &str,
    sort: &str,
    limit: usize,
    offset: usize,
) {
    append_filter(sql, filter);
    let sort = clean_sql_fragment(sort);
    if !sort.is_empty() {
        sql.push_str(" ORDER BY ");
        sql.push_str(&sort);
    }
    sql.push_str(&format!(" LIMIT {limit} OFFSET {offset}"));
}

fn append_filter(sql: &mut String, filter: &str) {
    let filter = clean_sql_fragment(filter);
    if !filter.is_empty() {
        sql.push_str(" WHERE ");
        sql.push_str(&filter);
    }
}

fn clean_sql_fragment(fragment: &str) -> String {
    fragment.trim().trim_end_matches(';').trim().to_string()
}

async fn connect(connection: &Connection, database: Option<&str>) -> Result<PgConnection, String> {
    let mut options = PgConnectOptions::new()
        .host(connection.host.as_deref().unwrap_or("localhost"))
        .port(connection.port.unwrap_or(5432))
        .username(connection.user.as_deref().unwrap_or(""))
        .database(database.unwrap_or(""));

    if let Some(password) = connection.password.as_deref() {
        options = options.password(password);
    }

    PgConnection::connect_with(&options)
        .await
        .map_err(|error| error.to_string())
}
