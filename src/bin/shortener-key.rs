//! Manages users and API keys in the shortener database.

use std::io;
use std::process;

use clap::{CommandFactory, Parser, Subcommand};
use clap_complete::Shell;

use shortener::{Database, DatabaseError};

/// Manage users and API keys for the URL shortener
#[derive(Parser)]
#[command(
  version,
  long_version = shortener::version_string(),
)]
struct Cli {
  /// Set the path to the SQLite database for users and API keys
  #[arg(short, long, default_value = "shortener.db")]
  database: String,

  /// Selects the subcommand to run
  #[command(subcommand)]
  action: Action,
}

/// Defines the subcommands supported by `shortener-key`.
#[derive(Subcommand)]
enum Action {
  /// Create a new user
  CreateUser {
    /// Set the new user's name
    username: String,
  },

  /// List all active users
  ListUsers,

  /// Deactivate a user and all of their API keys
  DeleteUser {
    /// Identify the user to deactivate
    username: String,
  },

  /// Create an API key for a user
  CreateKey {
    /// Identify the owner of the new API key
    username: String,
  },

  /// Check an API key or its hash
  CheckKey {
    /// Specify the API key or hash to check
    key: String,
  },

  /// List the hashes of a user's active API keys
  ListKeys {
    /// Identify the owner of the keys to list
    username: String,
  },

  /// Revoke an API key by value or hash
  DeleteKey {
    /// Identify the API key by its value or hash
    key: String,
  },

  /// Write a shell completion script to stdout
  Completions {
    /// Select the shell for the completion script
    shell: Shell,
  },
}

/// Prints an error to standard error and exits with status 1.
fn die(message: impl AsRef<str>) -> ! {
  eprintln!("{message}", message = message.as_ref());
  process::exit(1);
}

fn main() {
  let cli = Cli::parse();

  if let Action::Completions { shell } = cli.action {
    clap_complete::generate(
      shell,
      &mut Cli::command(),
      "shortener-key",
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
    Action::CreateUser { username } => create_user(&database, &username),
    Action::ListUsers => list_users(&database),
    Action::DeleteUser { username } => delete_user(&database, &username),
    Action::CreateKey { username } => create_key(&database, &username),
    Action::CheckKey { key } => check_key(&database, &key),
    Action::ListKeys { username } => list_keys(&database, &username),
    Action::DeleteKey { key } => delete_key(&database, &key),
    Action::Completions { .. } => unreachable!(),
  }
}

/// Creates an active user, failing if the username is already taken.
fn create_user(database: &Database, username: &str) {
  match database.create_user(username) {
    Ok(()) => println!("User created successfully"),
    Err(DatabaseError::UsernameAlreadyInUse) => die("User already exists"),
    Err(error) => die(format!("Error creating user: {error}")),
  }
}

/// Prints active usernames, one per line.
fn list_users(database: &Database) {
  match database.list_users() {
    Ok(users) => {
      for user in users {
        println!("{user}");
      }
    }
    Err(error) => die(format!("Error listing users: {error}")),
  }
}

/// Deactivates a user and all of their API keys.
fn delete_user(database: &Database, username: &str) {
  match database.delete_user(username) {
    Ok(()) => println!("User deleted successfully"),
    Err(DatabaseError::NotFound) => die("User not found"),
    Err(error) => die(format!("Error deleting user: {error}")),
  }
}

/// Creates an API key for an active user and prints its plaintext value.
fn create_key(database: &Database, username: &str) {
  match database.create_api_key(username) {
    Ok(key) => println!("{key}"),
    Err(DatabaseError::NotFound) => die("User not found"),
    Err(error) => die(format!("Error creating API key: {error}")),
  }
}

/// Validates a key or its hash and prints the associated username.
fn check_key(database: &Database, key: &str) {
  match database.check_api_key(key) {
    Ok(username) => println!("Valid (user: {username})"),
    Err(DatabaseError::NotFound) => match database.check_api_key_by_hash(key) {
      Ok(username) => println!("Valid (user: {username})"),
      Err(DatabaseError::NotFound) => die("API key not valid"),
      Err(error) => die(format!("Error checking API key: {error}")),
    },
    Err(error) => die(format!("Error checking API key: {error}")),
  }
}

/// Prints the hashes of a user's active API keys, one per line.
fn list_keys(database: &Database, username: &str) {
  match database.list_api_keys(username) {
    Ok(keys) => {
      for key in keys {
        println!("{key}");
      }
    }
    Err(error) => die(format!("Error listing API keys: {error}")),
  }
}

/// Revokes an API key identified by its plaintext value or hash.
fn delete_key(database: &Database, key: &str) {
  match database.delete_api_key(key) {
    Ok(()) => println!("API key deleted successfully"),
    Err(DatabaseError::NotFound) => {
      match database.delete_api_key_by_hash(key) {
        Ok(()) => println!("API key deleted successfully"),
        Err(DatabaseError::NotFound) => die("API key not found"),
        Err(error) => die(format!("Error deleting API key: {error}")),
      }
    }
    Err(error) => die(format!("Error deleting API key: {error}")),
  }
}
