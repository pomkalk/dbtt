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
    fn table_properties<'a>(
        &'a self,
        connection: &'a Connection,
        database: &'a str,
        entity: &'a DatabaseEntity,
    ) -> MetadataFuture<'a, TableProperties>;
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
    ) -> MetadataFuture<'a, TableData>;
    fn table_count<'a>(
        &'a self,
        connection: &'a Connection,
        database: &'a str,
        entity: &'a DatabaseEntity,
        filter: &'a str,
    ) -> MetadataFuture<'a, usize>;
    fn execute_queries<'a>(
        &'a self,
        connection: &'a Connection,
        database: &'a str,
        queries: &'a [String],
    ) -> DriverFuture<'a>;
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

impl DatabaseEntityKind {
    pub fn label(self) -> &'static str {
        match self {
            Self::Table => "table",
            Self::View => "view",
        }
    }
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TableProperties {
    pub columns: Vec<TableColumn>,
    pub indexes: Vec<TableIndex>,
    pub info: Vec<TableInfoItem>,
}

#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct TableData {
    pub columns: Vec<String>,
    pub rows: Vec<Vec<String>>,
    pub limit: usize,
    pub offset: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableColumn {
    pub name: String,
    pub data_type: String,
    pub nullable: bool,
    pub default_value: Option<String>,
    pub primary_key: bool,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableIndex {
    pub name: String,
    pub columns: Vec<String>,
    pub unique: bool,
    pub definition: Option<String>,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TableInfoItem {
    pub label: String,
    pub value: String,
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

pub async fn table_properties(
    connection: &Connection,
    database: &str,
    entity: &DatabaseEntity,
) -> Result<TableProperties, String> {
    let driver = driver_for_connection(connection)?;
    driver
        .table_properties(connection, database, entity)
        .await
        .map_err(short_error)
}

pub async fn table_data(
    connection: &Connection,
    database: &str,
    entity: &DatabaseEntity,
    columns: &[TableColumn],
    limit: usize,
    offset: usize,
    filter: &str,
    sort: &str,
) -> Result<TableData, String> {
    let driver = driver_for_connection(connection)?;
    driver
        .table_data(
            connection, database, entity, columns, limit, offset, filter, sort,
        )
        .await
        .map_err(short_error)
}

pub async fn table_count(
    connection: &Connection,
    database: &str,
    entity: &DatabaseEntity,
    filter: &str,
) -> Result<usize, String> {
    let driver = driver_for_connection(connection)?;
    driver
        .table_count(connection, database, entity, filter)
        .await
        .map_err(short_error)
}

pub async fn execute_queries(
    connection: &Connection,
    database: &str,
    queries: &[String],
) -> Result<(), String> {
    let driver = driver_for_connection(connection)?;
    driver
        .execute_queries(connection, database, queries)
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
