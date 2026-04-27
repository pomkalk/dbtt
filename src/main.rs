mod app;
mod bindings;
mod cli;
mod connection_form;
mod connections;
mod constants;
mod database_view;
mod db;
mod error;
mod file_picker;
mod notifications;
mod project;
mod settings;
mod tui;

use app::App;
use clap::Parser;
use cli::Cli;
use connections::load_connections;
use project::ProjectPath;
use settings::load_settings;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let project_path = ProjectPath::resolve(cli.project)?;
    let connections = load_connections(project_path.as_path())?;
    let settings = load_settings(project_path.as_path())?;
    let app = App::new(project_path.as_path().to_path_buf(), connections, settings);

    tui::run(app).await?;

    Ok(())
}
