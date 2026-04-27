use std::collections::BTreeMap;

use sqlx::{
    Connection as _, Row,
    mysql::{MySqlConnectOptions, MySqlConnection},
};

use crate::{
    connections::Connection,
    db::{
        DatabaseDriver, DatabaseEntity, DatabaseEntityKind, TableColumn, TableData, TableIndex,
        TableInfoItem, TableProperties,
    },
};

pub struct MysqlDriver;

impl DatabaseDriver for MysqlDriver {
    fn test_connection<'a>(&'a self, connection: &'a Connection) -> super::DriverFuture<'a> {
        Box::pin(async move {
            let mut options = MySqlConnectOptions::new()
                .host(connection.host.as_deref().unwrap_or("localhost"))
                .port(connection.port.unwrap_or(3306))
                .username(connection.user.as_deref().unwrap_or(""))
                .database(connection.database.as_deref().unwrap_or(""));

            if let Some(password) = connection.password.as_deref() {
                options = options.password(password);
            }

            let mut connection = MySqlConnection::connect_with(&options)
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
            let databases = sqlx::query_as::<_, (String,)>("SHOW DATABASES")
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
                 WHERE table_schema = DATABASE() AND table_type IN ('BASE TABLE', 'VIEW') \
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
            let columns = sqlx::query_as::<_, (String, String, String, Option<String>, String)>(
                "SELECT column_name, column_type, is_nullable, column_default, column_key \
                 FROM information_schema.columns \
                 WHERE table_schema = DATABASE() AND table_name = ? \
                 ORDER BY ordinal_position",
            )
            .bind(&entity.name)
            .fetch_all(&mut connection)
            .await
            .map_err(|error| error.to_string())?
            .into_iter()
            .map(
                |(name, data_type, is_nullable, default_value, column_key)| TableColumn {
                    name,
                    data_type,
                    nullable: is_nullable == "YES",
                    default_value,
                    primary_key: column_key == "PRI",
                },
            )
            .collect::<Vec<_>>();

            let mut grouped_indexes = BTreeMap::<String, (bool, Vec<String>)>::new();
            for (name, non_unique, column) in sqlx::query_as::<_, (String, i32, String)>(
                "SELECT index_name, non_unique, column_name \
                 FROM information_schema.statistics \
                 WHERE table_schema = DATABASE() AND table_name = ? \
                 ORDER BY index_name, seq_in_index",
            )
            .bind(&entity.name)
            .fetch_all(&mut connection)
            .await
            .map_err(|error| error.to_string())?
            {
                let entry = grouped_indexes
                    .entry(name)
                    .or_insert_with(|| (non_unique == 0, Vec::new()));
                entry.1.push(column);
            }
            let indexes = grouped_indexes
                .into_iter()
                .map(|(name, (unique, columns))| TableIndex {
                    name,
                    columns,
                    unique,
                    definition: None,
                })
                .collect::<Vec<_>>();

            let table_info =
                sqlx::query_as::<_, (String, Option<String>, Option<u64>, Option<String>)>(
                    "SELECT table_type, engine, table_rows, table_collation \
                 FROM information_schema.tables \
                 WHERE table_schema = DATABASE() AND table_name = ?",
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
                    label: "Name".to_string(),
                    value: entity.name.clone(),
                },
                TableInfoItem {
                    label: "Kind".to_string(),
                    value: entity.kind.label().to_string(),
                },
            ];
            if let Some((table_type, engine, rows, collation)) = table_info {
                info.extend([
                    TableInfoItem {
                        label: "Table type".to_string(),
                        value: table_type,
                    },
                    TableInfoItem {
                        label: "Engine".to_string(),
                        value: engine.unwrap_or_else(|| "-".to_string()),
                    },
                    TableInfoItem {
                        label: "Rows estimate".to_string(),
                        value: rows
                            .map(|rows| rows.to_string())
                            .unwrap_or_else(|| "-".to_string()),
                    },
                    TableInfoItem {
                        label: "Collation".to_string(),
                        value: collation.unwrap_or_else(|| "-".to_string()),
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
                    format!("CAST({column_name} AS CHAR) AS {column_name}")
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
            let mut sql = format!("SELECT COUNT(*) FROM {}", quote_identifier(&entity.name));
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
    format!("`{}`", value.replace('`', "``"))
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

async fn connect(
    connection: &Connection,
    database: Option<&str>,
) -> Result<MySqlConnection, String> {
    let mut options = MySqlConnectOptions::new()
        .host(connection.host.as_deref().unwrap_or("localhost"))
        .port(connection.port.unwrap_or(3306))
        .username(connection.user.as_deref().unwrap_or(""))
        .database(database.unwrap_or(""));

    if let Some(password) = connection.password.as_deref() {
        options = options.password(password);
    }

    MySqlConnection::connect_with(&options)
        .await
        .map_err(|error| error.to_string())
}
