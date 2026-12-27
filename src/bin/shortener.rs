//! Runs the URL shortener HTTP server.

use std::io;
use std::process;

use clap::{CommandFactory, Parser, Subcommand};
use clap_complete::Shell;

use shortener::{Config, Logger, Shortener};

/// Serve the URL shortener over HTTP
#[derive(Parser)]
#[command(
  version,
  long_version = shortener::version_string(),
)]
struct Cli {
  /// Require authentication to create short URLs
  #[arg(long)]
  auth: bool,

  /// Set the listening port for HTTP requests
  #[arg(long, default_value_t = 8080)]
  listen_port: u16,

  /// Set the prefix for short URLs, e.g. <https://example.com/>
  #[arg(long)]
  url_prefix: Option<String>,

  /// Redirect the root path to this URL in place of the default home page
  #[arg(long)]
  main_page: Option<String>,

  /// Set the length of generated short codes
  #[arg(long, default_value_t = 6)]
  code_length: usize,

  /// Set the path to the SQLite database for URLs and API keys
  #[arg(long, default_value = "shortener.db")]
  database: String,

  /// Set the path to the access log file
  #[arg(long, default_value = "access.log")]
  log_file: String,

  /// Trust the X-Forwarded-For header from a reverse proxy
  #[arg(long)]
  trust_proxy: bool,

  /// Selects a subcommand to run instead of starting the server
  #[command(subcommand)]
  command: Option<Command>,
}

/// Defines subcommands that run without starting the HTTP server.
#[derive(Subcommand)]
enum Command {
  /// Write a shell completion script to stdout
  Completions {
    /// Select the shell for the completion script
    shell: Shell,
  },
}

impl From<Cli> for Config {
  fn from(cli: Cli) -> Config {
    let url_prefix = cli.url_prefix.unwrap_or_else(|| {
      let listen_port = cli.listen_port;
      if listen_port == 80 {
        "http://localhost/".to_owned()
      } else {
        format!("http://localhost:{listen_port}/")
      }
    });
    Config {
      auth: cli.auth,
      listen_port: cli.listen_port,
      url_prefix,
      main_page: cli.main_page,
      code_length: cli.code_length,
      database: cli.database,
      log_file: cli.log_file,
      trust_proxy: cli.trust_proxy,
    }
  }
}

#[tokio::main]
async fn main() {
  let cli = Cli::parse();

  if let Some(Command::Completions { shell }) = cli.command {
    clap_complete::generate(
      shell,
      &mut Cli::command(),
      "shortener",
      &mut io::stdout(),
    );
    return;
  }

  let config: Config = cli.into();

  if let Err(error) = Logger::init(&config.log_file) {
    eprintln!("Failed to open log file: {error}");
    process::exit(1);
  }

  log::info!("Config: {config:?}");

  let shortener = match Shortener::new(config) {
    Ok(shortener) => shortener,
    Err(error) => {
      log::error!("Failed to create shortener: {error}");
      process::exit(1);
    }
  };

  log::info!("Starting HTTP server");
  if let Err(error) = shortener.listen_and_serve().await {
    log::error!("{error}");
    process::exit(1);
  }
}
