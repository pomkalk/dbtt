mod cli;
mod error;
mod project;

use clap::Parser;
use cli::Cli;
use project::ProjectPath;

#[tokio::main]
async fn main() -> anyhow::Result<()> {
    let cli = Cli::parse();
    let project_path = ProjectPath::resolve(cli.project)?;

    println!("Project path: {}", project_path.as_path().display());

    Ok(())
}
