mod mysql;
mod postgres;
mod sqlite;

use std::{future::Future, pin::Pin, time::Duration};

use crate::connections::Connection;

const DEFAULT_TIMEOUT_MS: u64 = 5_000;

pub(super) type DriverFuture<'a> = Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>>;

pub trait DatabaseDriver {
    fn test_connection<'a>(&'a self, connection: &'a Connection) -> DriverFuture<'a>;
}

pub async fn test_connection(connection: &Connection) -> Result<(), String> {
    if connection.use_ssh {
        return Err("SSH tunnel test is not implemented yet".to_string());
    }

    let timeout =
        Duration::from_millis(connection.connect_timeout_ms.unwrap_or(DEFAULT_TIMEOUT_MS));
    let driver: &dyn DatabaseDriver = match connection.driver.as_deref() {
        Some("postgres" | "postgresql") => &postgres::PostgresDriver,
        Some("mysql" | "mariadb") => &mysql::MysqlDriver,
        Some("sqlite") => &sqlite::SqliteDriver,
        Some(driver) => return Err(format!("unsupported driver `{driver}`")),
        None => return Err("driver is not set".to_string()),
    };

    with_timeout(timeout, driver.test_connection(connection))
        .await
        .map_err(short_error)
}

async fn with_timeout<T>(
    timeout: Duration,
    future: impl Future<Output = Result<T, String>>,
) -> Result<T, String> {
    tokio::time::timeout(timeout, future)
        .await
        .map_err(|_| "connection test timed out".to_string())?
}

fn short_error(error: String) -> String {
    let message = error
        .lines()
        .next()
        .unwrap_or("connection failed")
        .trim()
        .trim_end_matches(':')
        .trim()
        .to_string();

    if message.is_empty() {
        "connection failed".to_string()
    } else {
        message
    }
}
