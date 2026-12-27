//! Logs server activity to standard output and a file.

use std::fs::{File, OpenOptions};
use std::io::{self, Write};
use std::sync::Mutex;

use chrono::Local;
use log::{LevelFilter, Log, Metadata, Record};

/// Writes timestamped messages to both stdout and a file.
pub struct Logger {
  /// Serializes writes to the log file to keep concurrent entries separate.
  file: Mutex<File>,
}

impl Logger {
  /// Initializes the global logger, writing log messages to `path`.
  ///
  /// Creates the log file if it does not exist or appends to it otherwise.
  /// On Unix systems, it creates the file with `0600` permissions.
  ///
  /// # Errors
  ///
  /// Returns an error if the file cannot be opened or the logger has
  /// already been set.
  pub fn init(path: &str) -> io::Result<()> {
    let mut options = OpenOptions::new();
    options.create(true).append(true).write(true);

    #[cfg(unix)]
    {
      use std::os::unix::fs::OpenOptionsExt;
      options.mode(0o600);
    }

    let logger = Box::new(Self {
      file: Mutex::new(options.open(path)?),
    });
    log::set_boxed_logger(logger)
      .map(|()| log::set_max_level(LevelFilter::Info))
      .map_err(io::Error::other)
  }
}

impl Log for Logger {
  fn enabled(&self, _metadata: &Metadata) -> bool {
    true
  }

  fn log(&self, record: &Record) {
    let line = format!(
      "[{timestamp}] {args}",
      timestamp = timestamp(),
      args = record.args(),
    );
    println!("{line}");
    if let Ok(mut file) = self.file.lock() {
      let _ = writeln!(file, "{line}");
    }
  }

  fn flush(&self) {}
}

/// Formats the current local time with microsecond precision.
fn timestamp() -> String {
  Local::now().format("%Y-%m-%d %H:%M:%S%.6f").to_string()
}
