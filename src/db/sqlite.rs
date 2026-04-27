use sqlx::{Connection as _, sqlite::SqliteConnection};

use crate::{connections::Connection, db::DatabaseDriver};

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
}
