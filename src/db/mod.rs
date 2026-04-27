mod mysql;
mod postgres;
mod sqlite;

use std::{future::Future, pin::Pin, time::Duration};

use crate::connections::Connection;

const DEFAULT_TIMEOUT_MS: u64 = 5_000;

pub(super) type DriverFuture<'a> = Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>>;

pub trait DatabaseDriver {
    fn test_connection<'a>(&'a self, connection: &'a Connection) -> DriverFuture<'a>;
    fn list_databases<'a>(&'a self, connection: &'a Connection) -> MetadataFuture<'a, Vec<String>>;
    fn list_entities<'a>(
        &'a self,
        connection: &'a Connection,
        database: &'a str,
    ) -> MetadataFuture<'a, Vec<DatabaseEntity>>;
}

pub(super) type MetadataFuture<'a, T> =
    Pin<Box<dyn Future<Output = Result<T, String>> + Send + 'a>>;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DatabaseEntity {
    pub name: String,
    pub kind: DatabaseEntityKind,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum DatabaseEntityKind {
    Table,
    View,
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

pub async fn list_databases(connection: &Connection) -> Result<Vec<String>, String> {
    let driver = driver_for_connection(connection)?;
    driver
        .list_databases(connection)
        .await
        .map_err(short_error)
        .map(sorted_unique)
}

pub async fn list_entities(
    connection: &Connection,
    database: &str,
) -> Result<Vec<DatabaseEntity>, String> {
    let driver = driver_for_connection(connection)?;
    driver
        .list_entities(connection, database)
        .await
        .map_err(short_error)
}

fn driver_for_connection(connection: &Connection) -> Result<&'static dyn DatabaseDriver, String> {
    match connection.driver.as_deref() {
        Some("postgres" | "postgresql") => Ok(&postgres::PostgresDriver),
        Some("mysql" | "mariadb") => Ok(&mysql::MysqlDriver),
        Some("sqlite") => Ok(&sqlite::SqliteDriver),
        Some(driver) => Err(format!("unsupported driver `{driver}`")),
        None => Err("driver is not set".to_string()),
    }
}

async fn with_timeout<T>(
    timeout: Duration,
    future: impl Future<Output = Result<T, String>>,
) -> Result<T, String> {
    tokio::time::timeout(timeout, future)
        .await
        .map_err(|_| "connection test timed out".to_string())?
}

fn sorted_unique(mut values: Vec<String>) -> Vec<String> {
    values.sort();
    values.dedup();
    values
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
