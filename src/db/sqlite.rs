use sqlx::{Connection as _, sqlite::SqliteConnection};

use crate::{
    connections::Connection,
    db::{DatabaseDriver, DatabaseEntity, DatabaseEntityKind},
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
