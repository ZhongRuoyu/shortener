//! Defines settings for HTTP requests, URL generation, storage, and logging.

/// Configures the URL shortener at runtime.
#[derive(Clone, Debug)]
pub struct Config {
  /// Determines whether creating short URLs requires authentication.
  pub auth: bool,
  /// Specifies the TCP port the HTTP server listens on.
  pub listen_port: u16,
  /// Specifies the prefix for short URLs, e.g. `https://example.com/`.
  pub url_prefix: String,
  /// Specifies the optional redirect destination for the root path (`/`).
  pub main_page: Option<String>,
  /// Sets the number of random characters in a generated short code.
  pub code_length: usize,
  /// Specifies the path to the SQLite database file.
  pub database: String,
  /// Specifies the path to the access log file.
  pub log_file: String,
  /// Determines whether the server trusts a proxy's `X-Forwarded-For` header.
  pub trust_proxy: bool,
}
