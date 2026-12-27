//! Manages shortened URLs directly in the shortener database.

use std::error;
use std::io;
use std::process;

use chrono::{TimeZone, Utc};
use clap::{CommandFactory, Parser, Subcommand};
use clap_complete::Shell;
use serde::Serialize;
use shortener::UrlInfo;
use tabled::Table;
use tabled::Tabled;
use url::Url;

use shortener::{Database, DatabaseError, generate_code, is_valid_code};

/// Manage shortened URLs
#[derive(Parser)]
#[command(
  version,
  long_version = shortener::version_string(),
)]
struct Cli {
  /// Set the path to the SQLite database for short URLs
  #[arg(short, long, default_value = "shortener.db")]
  database: String,

  /// Selects the subcommand to run
  #[command(subcommand)]
  action: Action,
}

/// Defines the subcommands supported by `shortener-url`.
#[derive(Subcommand)]
enum Action {
  /// Assign a custom or generated short code to a URL
  Create {
    /// Specify the target URL to shorten
    url: String,

    /// Specify a custom code in place of a generated one
    code: Option<String>,

    /// Set the length of generated short codes
    #[arg(long, default_value_t = 6)]
    code_length: usize,

    /// Set the creator's name (defaults to the current system user)
    #[arg(long)]
    created_by: Option<String>,
  },

  /// List all short codes
  List {
    /// Set the output format for the URL list
    #[arg(long, default_value = "table", value_enum)]
    format: ListFormat,
  },

  /// Show information about a short code
  Get {
    /// Specify the short code to look up
    code: String,

    /// Set the format for code details (shows only the target URL by default)
    #[arg(long, value_enum)]
    format: Option<GetFormat>,
  },

  /// Delete a short code
  Delete {
    /// Specify the short code to delete
    code: String,
  },

  /// Write a shell completion script to stdout
  Completions {
    /// Select the shell for the completion script
    shell: Shell,
  },
}

/// Defines the output formats for the `list` subcommand.
#[derive(clap::ValueEnum, Clone)]
enum ListFormat {
  /// Show one row per code with UTC timestamps
  Table,
  /// Print a JSON array with Unix timestamps
  Json,
  /// Print CSV rows with a header and Unix timestamps
  Csv,
}

/// Defines the formats accepted by `get --format`.
#[derive(clap::ValueEnum, Clone)]
enum GetFormat {
  /// Show labeled fields with UTC timestamps
  Plain,
  /// Print a JSON object with Unix timestamps
  Json,
  /// Print a CSV row with a header and Unix timestamps
  Csv,
}

/// Represents a short URL as a table row.
#[derive(Tabled)]
struct UrlInfoTabled {
  /// Shows the short code.
  code: String,
  /// Shows the target URL.
  url: String,
  /// Shows the creation time in UTC.
  created_at: String,
  /// Identifies the creator of the code.
  created_by: String,
  /// Shows the number of hits recorded for the code.
  hits: i64,
  /// Shows the last hit time in UTC, or `never` if there are no hits.
  last_hit: String,
}

impl From<UrlInfo> for UrlInfoTabled {
  fn from(url_info: UrlInfo) -> Self {
    UrlInfoTabled {
      code: url_info.code,
      url: url_info.url,
      created_at: format_timestamp(url_info.created_at),
      created_by: url_info.created_by,
      hits: url_info.hits,
      last_hit: format_optional_timestamp(url_info.last_hit),
    }
  }
}

/// Represents a short URL with Unix timestamps for JSON and CSV output.
#[derive(Serialize)]
struct UrlInfoRaw {
  /// Holds the short code.
  code: String,
  /// Holds the target URL.
  url: String,
  /// Records the creation time in seconds since the Unix epoch.
  created_at: i64,
  /// Identifies the creator of the code.
  created_by: String,
  /// Holds the number of hits recorded for the code.
  hits: i64,
  /// Holds the Unix timestamp of the last hit, or `None` if there are no hits.
  last_hit: Option<i64>,
}

impl From<UrlInfo> for UrlInfoRaw {
  fn from(url_info: UrlInfo) -> Self {
    UrlInfoRaw {
      code: url_info.code,
      url: url_info.url,
      created_at: url_info.created_at,
      created_by: url_info.created_by,
      hits: url_info.hits,
      last_hit: url_info.last_hit,
    }
  }
}

/// Prints an error to standard error and exits with status 1.
fn die(message: impl AsRef<str>) -> ! {
  eprintln!("{message}", message = message.as_ref());
  process::exit(1);
}

/// Formats a Unix timestamp in UTC, keeping the raw value if out of range.
fn format_timestamp(ts: i64) -> String {
  Utc.timestamp_opt(ts, 0).single().map_or_else(
    || ts.to_string(),
    |dt| dt.format("%Y-%m-%d %H:%M:%S UTC").to_string(),
  )
}

/// Formats the last hit time or returns `never` for an unused code.
fn format_optional_timestamp(ts: Option<i64>) -> String {
  ts.map_or_else(|| "never".to_owned(), format_timestamp)
}

/// Checks whether the input parses as an HTTP or HTTPS URL.
fn is_valid_http_url(input: &str) -> bool {
  Url::parse(input).is_ok_and(|url| matches!(url.scheme(), "http" | "https"))
}

/// Uses `USER` or `USERNAME` as the creator, falling back to `unknown`.
fn default_created_by() -> String {
  std::env::var("USER")
    .or_else(|_| std::env::var("USERNAME"))
    .unwrap_or_else(|_| "unknown".to_owned())
}

fn main() {
  let cli = Cli::parse();

  if let Action::Completions { shell } = cli.action {
    clap_complete::generate(
      shell,
      &mut Cli::command(),
      "shortener-url",
      &mut io::stdout(),
    );
    return;
  }

  let db_path = cli.database;
  let database = match Database::new(&db_path, false) {
    Ok(database) => database,
    Err(error) => die(format!("Error opening database: {error}")),
  };
  if let Err(error) = database.init() {
    die(format!("Error initializing database: {error}"));
  }

  match cli.action {
    Action::Create {
      url,
      code: None,
      code_length,
      created_by,
    } => {
      create_generated(&database, &url, code_length, created_by);
    }
    Action::Create {
      url,
      code: Some(code),
      code_length: _,
      created_by,
    } => {
      create_custom(&database, &url, &code, created_by);
    }
    Action::List { format } => list_codes(&database, &format),
    Action::Get { code, format } => get_code(&database, &code, format.as_ref()),
    Action::Delete { code } => delete_code(&database, &code),
    Action::Completions { .. } => unreachable!(),
  }
}

/// Tries up to three random codes and prints the first one stored for the URL.
fn create_generated(
  database: &Database,
  url: &str,
  code_length: usize,
  created_by: Option<String>,
) {
  if !is_valid_http_url(url) {
    die("Invalid URL");
  }

  let created_by = created_by.unwrap_or_else(default_created_by);
  for _ in 0..3 {
    let code = generate_code(code_length);
    match database.create_code(url, &code, created_by.as_str()) {
      Ok(()) => {
        println!("{code}");
        return;
      }
      Err(DatabaseError::CodeAlreadyInUse) => (),
      Err(error) => die(format!("Error creating code: {error}")),
    }
  }

  die("Could not generate a code; try again");
}

/// Validates the URL and custom code, stores the mapping, and prints the code.
fn create_custom(
  database: &Database,
  url: &str,
  code: &str,
  created_by: Option<String>,
) {
  if !is_valid_http_url(url) {
    die("Invalid URL");
  }
  if !is_valid_code(code) {
    die("Invalid code");
  }

  let created_by = created_by.unwrap_or_else(default_created_by);
  match database.create_code(url, code, created_by.as_str()) {
    Ok(()) => println!("{code}"),
    Err(DatabaseError::CodeAlreadyInUse) => die("Code already in use"),
    Err(error) => die(format!("Error creating code: {error}")),
  }
}

/// Prints all short URLs in creation order using the selected format.
fn list_codes(database: &Database, format: &ListFormat) {
  let codes = match database.list_codes() {
    Ok(codes) => codes,
    Err(error) => die(format!("Error listing codes: {error}")),
  };

  match format {
    ListFormat::Table => {
      let list: Vec<UrlInfoTabled> =
        codes.into_iter().map(UrlInfoTabled::from).collect();
      let table = Table::new(list);
      println!("{table}");
    }
    ListFormat::Json => {
      let list: Vec<UrlInfoRaw> =
        codes.into_iter().map(UrlInfoRaw::from).collect();
      let json = match serde_json::to_string_pretty(&list) {
        Ok(json) => json,
        Err(error) => die(format!("Error serializing JSON: {error}")),
      };
      println!("{json}");
    }
    ListFormat::Csv => {
      let mut wtr = csv::Writer::from_writer(Vec::new());
      match move || -> Result<String, Box<dyn error::Error>> {
        for info in codes {
          wtr.serialize(UrlInfoRaw::from(info))?;
        }
        wtr.flush()?;
        Ok(String::from_utf8(wtr.into_inner()?).unwrap_or_default())
      }() {
        Ok(csv) => print!("{csv}"),
        Err(error) => die(format!("Error writing CSV: {error}")),
      }
    }
  }
}

/// Prints the target URL or formatted details without recording a hit.
fn get_code(database: &Database, code: &str, format: Option<&GetFormat>) {
  let info = match database.get_url_info(code) {
    Ok(info) => info,
    Err(DatabaseError::NotFound) => die("Code not found"),
    Err(error) => die(format!("Error retrieving code: {error}")),
  };

  match format {
    None => {
      println!("{}", info.url);
    }
    Some(GetFormat::Plain) => {
      println!("Code:       {}", info.code);
      println!("URL:        {}", info.url);
      println!("Created at: {}", format_timestamp(info.created_at));
      println!("Created by: {}", info.created_by);
      println!("Hits:       {}", info.hits);
      println!("Last hit:   {}", format_optional_timestamp(info.last_hit));
    }
    Some(GetFormat::Json) => {
      let json = match serde_json::to_string_pretty(&UrlInfoRaw::from(info)) {
        Ok(json) => json,
        Err(error) => die(format!("Error serializing JSON: {error}")),
      };
      println!("{json}");
    }
    Some(GetFormat::Csv) => {
      let mut wtr = csv::Writer::from_writer(Vec::new());
      match move || -> Result<String, Box<dyn error::Error>> {
        wtr.serialize(UrlInfoRaw::from(info))?;
        wtr.flush()?;
        Ok(String::from_utf8(wtr.into_inner()?).unwrap_or_default())
      }() {
        Ok(csv) => print!("{csv}"),
        Err(error) => die(format!("Error writing CSV: {error}")),
      }
    }
  }
}

/// Removes a short code and its URL mapping from the database.
fn delete_code(database: &Database, code: &str) {
  match database.delete_code(code) {
    Ok(()) => println!("Code deleted successfully"),
    Err(DatabaseError::NotFound) => die("Code not found"),
    Err(error) => die(format!("Error deleting code: {error}")),
  }
}
