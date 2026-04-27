use sqlx::{
    Connection as _,
    postgres::{PgConnectOptions, PgConnection},
};

use crate::{
    connections::Connection,
    db::{DatabaseDriver, DatabaseEntity, DatabaseEntityKind},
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
