use std::path::PathBuf;

use clap::Parser;

#[derive(Debug, Parser)]
#[command(name = "dbtt", version, about = "TUI database client")]
pub struct Cli {
    /// Path to the dbtt project directory.
    #[arg(short = 'p', long = "project", value_name = "PATH")]
    pub project: Option<PathBuf>,
}
