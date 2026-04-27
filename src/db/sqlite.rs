use sqlx::{Connection as _, Row, sqlite::SqliteConnection};

use crate::{
    connections::Connection,
    db::{
        DatabaseDriver, DatabaseEntity, DatabaseEntityKind, TableColumn, TableData, TableIndex,
        TableInfoItem, TableProperties,
    },
};

pub struct SqliteDriver;

impl DatabaseDriver for SqliteDriver {
    fn test_connection<'a>(&'a self, connection: &'a Connection) -> super::DriverFuture<'a> {
        Box::pin(async move {
            let path = connection
                .database
                .as_deref()
                .filter(|path| !path.is_empty())
                .ok_or_else(|| "SQLite file path is not set".to_string())?;
            let url = if path.starts_with("sqlite:") {
                path.to_string()
            } else {
                format!("sqlite:{path}")
            };

            let mut connection = SqliteConnection::connect(&url)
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
        Box::pin(async move { Ok(vec![sqlite_database_name(connection)]) })
    }

    fn list_entities<'a>(
        &'a self,
        connection: &'a Connection,
        _database: &'a str,
    ) -> super::MetadataFuture<'a, Vec<DatabaseEntity>> {
        Box::pin(async move {
            let url = sqlite_url(connection)?;
            let mut connection = SqliteConnection::connect(&url)
                .await
                .map_err(|error| error.to_string())?;
            let entities = sqlx::query_as::<_, (String, String)>(
                "SELECT name, type FROM sqlite_master \
                 WHERE type IN ('table', 'view') AND name NOT LIKE 'sqlite_%' \
                 ORDER BY type, name",
            )
            .fetch_all(&mut connection)
            .await
            .map_err(|error| error.to_string())?
            .into_iter()
            .map(|(name, kind)| DatabaseEntity {
                name,
                kind: if kind == "view" {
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
            let url = sqlite_url(connection)?;
            let mut connection = SqliteConnection::connect(&url)
                .await
                .map_err(|error| error.to_string())?;
            let table_name = quote_identifier(&entity.name);

            let columns = sqlx::query_as::<_, (i64, String, String, i64, Option<String>, i64)>(
                &format!("PRAGMA table_info({table_name})"),
            )
            .fetch_all(&mut connection)
            .await
            .map_err(|error| error.to_string())?
            .into_iter()
            .map(
                |(_, name, data_type, not_null, default_value, primary_key)| TableColumn {
                    name,
                    data_type,
                    nullable: not_null == 0,
                    default_value,
                    primary_key: primary_key > 0,
                },
            )
            .collect::<Vec<_>>();

            let mut indexes = Vec::new();
            for (_, name, unique, _, _) in sqlx::query_as::<_, (i64, String, i64, String, i64)>(
                &format!("PRAGMA index_list({table_name})"),
            )
            .fetch_all(&mut connection)
            .await
            .map_err(|error| error.to_string())?
            {
                let index_name = quote_identifier(&name);
                let columns = sqlx::query_as::<_, (i64, i64, String)>(&format!(
                    "PRAGMA index_info({index_name})"
                ))
                .fetch_all(&mut connection)
                .await
                .map_err(|error| error.to_string())?
                .into_iter()
                .map(|(_, _, column)| column)
                .collect();
                indexes.push(TableIndex {
                    name,
                    columns,
                    unique: unique == 1,
                    definition: None,
                });
            }

            let row_count =
                sqlx::query_as::<_, (i64,)>(&format!("SELECT COUNT(*) FROM {table_name}"))
                    .fetch_one(&mut connection)
                    .await
                    .map(|row| row.0.to_string())
                    .unwrap_or_else(|_| "-".to_string());
            connection
                .close()
                .await
                .map_err(|error| error.to_string())?;

            Ok(TableProperties {
                columns,
                indexes,
                info: vec![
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
                    TableInfoItem {
                        label: "Rows".to_string(),
                        value: row_count,
                    },
                ],
            })
        })
    }

    fn table_data<'a>(
        &'a self,
        connection: &'a Connection,
        _database: &'a str,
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

            let url = sqlite_url(connection)?;
            let mut connection = SqliteConnection::connect(&url)
                .await
                .map_err(|error| error.to_string())?;
            let select_columns = columns
                .iter()
                .map(|column| {
                    let column_name = quote_identifier(&column.name);
                    format!("CAST({column_name} AS TEXT) AS {column_name}")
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
        _database: &'a str,
        entity: &'a DatabaseEntity,
        filter: &'a str,
    ) -> super::MetadataFuture<'a, usize> {
        Box::pin(async move {
            let url = sqlite_url(connection)?;
            let mut connection = SqliteConnection::connect(&url)
                .await
                .map_err(|error| error.to_string())?;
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
        _database: &'a str,
        queries: &'a [String],
    ) -> super::DriverFuture<'a> {
        Box::pin(async move {
            let url = sqlite_url(connection)?;
            let mut connection = SqliteConnection::connect(&url)
                .await
                .map_err(|error| error.to_string())?;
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

fn sqlite_url(connection: &Connection) -> Result<String, String> {
    let path = connection
        .database
        .as_deref()
        .filter(|path| !path.is_empty())
        .ok_or_else(|| "SQLite file path is not set".to_string())?;
    Ok(if path.starts_with("sqlite:") {
        path.to_string()
    } else {
        format!("sqlite:{path}")
    })
}

fn sqlite_database_name(connection: &Connection) -> String {
    connection
        .database
        .as_deref()
        .and_then(|path| std::path::Path::new(path).file_name())
        .map(|name| name.to_string_lossy().to_string())
        .filter(|name| !name.is_empty())
        .unwrap_or_else(|| "main".to_string())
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
