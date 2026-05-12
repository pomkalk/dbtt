mod mysql;
mod postgres;
mod sqlite;

use std::{future::Future, path::PathBuf, pin::Pin, sync::Arc, time::Duration};

use crate::connections::Connection;
use russh::{
    Disconnect, client,
    keys::{PrivateKeyWithHashAlg, load_secret_key},
};
use tokio::{
    io::copy_bidirectional,
    net::TcpListener,
    sync::{Mutex, mpsc},
    task::{JoinHandle, JoinSet},
};

const DEFAULT_TIMEOUT_MS: u64 = 5_000;

pub(super) type DriverFuture<'a> = Pin<Box<dyn Future<Output = Result<(), String>> + Send + 'a>>;

pub trait DatabaseDriver: Sync {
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

struct SshClient;

impl client::Handler for SshClient {
    type Error = russh::Error;

    async fn check_server_key(
        &mut self,
        _server_public_key: &russh::keys::ssh_key::PublicKey,
    ) -> Result<bool, Self::Error> {
        Ok(true)
    }
}

struct SshTunnel {
    ssh: Arc<Mutex<client::Handle<SshClient>>>,
    forward_task: JoinHandle<()>,
    error_rx: mpsc::UnboundedReceiver<String>,
}

impl Drop for SshTunnel {
    fn drop(&mut self) {
        self.forward_task.abort();
    }
}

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
    let timeout =
        Duration::from_millis(connection.connect_timeout_ms.unwrap_or(DEFAULT_TIMEOUT_MS));
    let driver = driver_for_connection(connection)?;
    let future = async {
        let (tunneled, mut tunnel) = connection_for_driver(connection).await?;
        run_with_tunnel(&mut tunnel, driver.test_connection(&tunneled)).await
    };

    with_timeout(timeout, future).await.map_err(short_error)
}

pub async fn list_databases(connection: &Connection) -> Result<Vec<String>, String> {
    let driver = driver_for_connection(connection)?;
    let (tunneled, mut tunnel) = connection_for_driver(connection).await?;
    run_with_tunnel(&mut tunnel, driver.list_databases(&tunneled))
        .await
        .map_err(short_error)
        .map(sorted_unique)
}

pub async fn list_entities(
    connection: &Connection,
    database: &str,
) -> Result<Vec<DatabaseEntity>, String> {
    let driver = driver_for_connection(connection)?;
    let (tunneled, mut tunnel) = connection_for_driver(connection).await?;
    run_with_tunnel(&mut tunnel, driver.list_entities(&tunneled, database))
        .await
        .map_err(short_error)
}

pub async fn table_properties(
    connection: &Connection,
    database: &str,
    entity: &DatabaseEntity,
) -> Result<TableProperties, String> {
    let driver = driver_for_connection(connection)?;
    let (tunneled, mut tunnel) = connection_for_driver(connection).await?;
    run_with_tunnel(
        &mut tunnel,
        driver.table_properties(&tunneled, database, entity),
    )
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
    let (tunneled, mut tunnel) = connection_for_driver(connection).await?;
    run_with_tunnel(
        &mut tunnel,
        driver.table_data(
            &tunneled, database, entity, columns, limit, offset, filter, sort,
        ),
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
    let (tunneled, mut tunnel) = connection_for_driver(connection).await?;
    run_with_tunnel(
        &mut tunnel,
        driver.table_count(&tunneled, database, entity, filter),
    )
    .await
    .map_err(short_error)
}

pub async fn execute_queries(
    connection: &Connection,
    database: &str,
    queries: &[String],
) -> Result<(), String> {
    let driver = driver_for_connection(connection)?;
    let (tunneled, mut tunnel) = connection_for_driver(connection).await?;
    run_with_tunnel(
        &mut tunnel,
        driver.execute_queries(&tunneled, database, queries),
    )
    .await
    .map_err(short_error)
}

async fn connection_for_driver(
    connection: &Connection,
) -> Result<(Connection, Option<SshTunnel>), String> {
    if !connection.use_ssh {
        return Ok((connection.clone(), None));
    }
    if matches!(connection.driver.as_deref(), Some("sqlite")) {
        return Err("SQLite connections cannot use an SSH TCP tunnel".to_string());
    }

    let ssh = Arc::new(Mutex::new(connect_ssh(connection).await?));
    let remote_host = connection
        .host
        .clone()
        .filter(|host| !host.trim().is_empty())
        .unwrap_or_else(|| "127.0.0.1".to_string());
    let remote_port = connection
        .port
        .unwrap_or_else(|| default_database_port(connection.driver.as_deref()));
    let listener = TcpListener::bind(("127.0.0.1", connection.local_forward_port.unwrap_or(0)))
        .await
        .map_err(|error| format!("failed to bind local SSH tunnel: {error}"))?;
    let local_port = listener
        .local_addr()
        .map_err(|error| format!("failed to read local SSH tunnel address: {error}"))?
        .port();
    let (forward_error_tx, forward_error_rx) = mpsc::unbounded_channel();
    let forward_task = spawn_ssh_forwarder(
        Arc::clone(&ssh),
        listener,
        remote_host,
        remote_port,
        forward_error_tx,
    );

    let mut tunneled = connection.clone();
    tunneled.use_ssh = false;
    tunneled.host = Some("127.0.0.1".to_string());
    tunneled.port = Some(local_port);

    Ok((
        tunneled,
        Some(SshTunnel {
            ssh,
            forward_task,
            error_rx: forward_error_rx,
        }),
    ))
}

async fn run_with_tunnel<T>(
    tunnel: &mut Option<SshTunnel>,
    future: impl Future<Output = Result<T, String>>,
) -> Result<T, String> {
    let Some(tunnel) = tunnel.as_mut() else {
        return future.await;
    };

    let result = tokio::select! {
        result = future => {
            if result.is_err() {
                if let Ok(error) = tunnel.error_rx.try_recv() {
                    Err(error)
                } else {
                    result
                }
            } else {
                result
            }
        },
        Some(error) = tunnel.error_rx.recv() => Err(error),
    };

    let _ = tunnel
        .ssh
        .lock()
        .await
        .disconnect(Disconnect::ByApplication, "done", "")
        .await;
    result
}

async fn connect_ssh(connection: &Connection) -> Result<client::Handle<SshClient>, String> {
    let ssh_host = connection
        .ssh_host
        .as_deref()
        .filter(|host| !host.trim().is_empty())
        .ok_or_else(|| "SSH host is not set".to_string())?;
    let ssh_port = connection.ssh_port.unwrap_or(22);
    let ssh_user = connection
        .ssh_user
        .as_deref()
        .filter(|user| !user.trim().is_empty())
        .ok_or_else(|| "SSH user is not set".to_string())?;
    let config = client::Config::default();
    let mut session = client::connect(Arc::new(config), (ssh_host, ssh_port), SshClient)
        .await
        .map_err(|error| format!("failed to connect SSH server: {error}"))?;

    let auth = match connection.ssh_auth.as_deref() {
        Some("password") => {
            let password = connection
                .ssh_password
                .as_deref()
                .ok_or_else(|| "SSH password is not set".to_string())?;
            session
                .authenticate_password(ssh_user, password)
                .await
                .map_err(|error| format!("SSH password authentication failed: {error}"))?
        }
        Some("private_key") | None => {
            let key_path = connection
                .ssh_private_key_path
                .as_deref()
                .filter(|path| !path.trim().is_empty())
                .ok_or_else(|| "SSH private key path is not set".to_string())?;
            let passphrase = connection.ssh_private_key_passphrase.as_deref();
            let key = load_secret_key(expand_home_path(key_path), passphrase)
                .map_err(|error| format!("failed to load SSH private key: {error}"))?;
            let hash = session
                .best_supported_rsa_hash()
                .await
                .map_err(|error| format!("failed to negotiate SSH key algorithm: {error}"))?
                .flatten();
            session
                .authenticate_publickey(ssh_user, PrivateKeyWithHashAlg::new(Arc::new(key), hash))
                .await
                .map_err(|error| format!("SSH private key authentication failed: {error}"))?
        }
        Some(auth) => return Err(format!("unsupported SSH auth `{auth}`")),
    };

    if auth.success() {
        Ok(session)
    } else {
        Err("SSH authentication failed".to_string())
    }
}

fn spawn_ssh_forwarder(
    ssh: Arc<Mutex<client::Handle<SshClient>>>,
    listener: TcpListener,
    remote_host: String,
    remote_port: u16,
    error_tx: mpsc::UnboundedSender<String>,
) -> JoinHandle<()> {
    tokio::spawn(async move {
        let mut connections = JoinSet::new();
        loop {
            tokio::select! {
                accepted = listener.accept() => {
                    let (mut inbound, origin) = match accepted {
                        Ok(accepted) => accepted,
                        Err(error) => {
                            let _ = error_tx.send(format!("SSH tunnel accept failed: {error}"));
                            break;
                        }
                    };
                    let ssh = Arc::clone(&ssh);
                    let remote_host = remote_host.clone();
                    let error_tx = error_tx.clone();
                    connections.spawn(async move {
                        let target_host = remote_host.clone();
                        let channel = {
                            let ssh = ssh.lock().await;
                            ssh.channel_open_direct_tcpip(
                                remote_host,
                                remote_port as u32,
                                "127.0.0.1",
                                origin.port() as u32,
                            ).await
                        };
                        let channel = match channel {
                            Ok(channel) => channel,
                            Err(error) => {
                                let _ = error_tx.send(format!(
                                    "SSH tunnel failed to open direct-tcpip channel to {target_host}:{remote_port}: {error}"
                                ));
                                return;
                            }
                        };
                        let mut outbound = channel.into_stream();
                        if let Err(error) = copy_bidirectional(&mut inbound, &mut outbound).await {
                            let _ = error_tx.send(format!("SSH tunnel I/O failed: {error}"));
                        }
                    });
                }
                Some(_) = connections.join_next() => {}
            }
        }
    })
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

fn default_database_port(driver: Option<&str>) -> u16 {
    match driver {
        Some("postgres" | "postgresql") => 5432,
        Some("mysql" | "mariadb") => 3306,
        _ => 0,
    }
}

fn expand_home_path(path: &str) -> PathBuf {
    if let Some(rest) = path.strip_prefix("~/") {
        if let Some(home) = std::env::var_os("HOME") {
            return PathBuf::from(home).join(rest);
        }
    }
    PathBuf::from(path)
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
