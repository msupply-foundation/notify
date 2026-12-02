use std::fmt::{Display, Formatter, Result};

use datasource::database_settings::PostgresSettings;
use repository::database_settings::SqliteSettings;
#[derive(serde::Deserialize, Clone)]
pub struct Settings {
    pub server: ServerSettings,
    pub database: SqliteSettings,
    pub mail: MailSettings,
    pub telegram: TelegramSettings,
    pub datasource: PostgresSettings,
    pub logging: Option<LoggingSettings>,
    #[serde(default)]
    pub backup: BackupSettings,
    #[serde(default)]
    pub alerts: AlertSettings,
    #[serde(default)]
    pub sending: SendSettings,
}

/// How often a notification that can't be sent is tried again
#[derive(serde::Deserialize, Clone, Debug)]
pub struct SendSettings {
    /// Tries in all, including the first
    #[serde(default = "default_max_attempts")]
    pub max_attempts: i32,
    /// Wait before the first retry; doubles each time
    #[serde(default = "default_retry_delay_minutes")]
    pub retry_delay_minutes: i64,
}

fn default_max_attempts() -> i32 {
    3
}

fn default_retry_delay_minutes() -> i64 {
    15
}

impl Default for SendSettings {
    fn default() -> Self {
        SendSettings {
            max_attempts: default_max_attempts(),
            retry_delay_minutes: default_retry_delay_minutes(),
        }
    }
}

impl SendSettings {
    /// At least one try
    pub fn attempts(&self) -> i32 {
        self.max_attempts.max(1)
    }

    /// When to try again after this many tries
    pub fn retry_at(&self, attempts_so_far: i32) -> chrono::NaiveDateTime {
        let doublings = (attempts_so_far.max(1) - 1).min(10) as u32;
        chrono::Utc::now().naive_utc()
            + chrono::Duration::minutes(self.retry_delay_minutes.max(0) * i64::pow(2, doublings))
    }
}

/// Who is told when a scheduled report fails or runs late
#[derive(serde::Deserialize, Clone, Default)]
pub struct AlertSettings {
    /// Default failure contact; a notification can set its own
    pub failure_email: Option<String>,
}

#[derive(serde::Deserialize, Clone)]
pub struct ServerSettings {
    pub port: u16,
    /// Allow to run the server in http mode
    /// Sets the allowed origin for cors requests
    pub cors_origins: Vec<String>,
    /// Directory where the server stores its data, e.g. sqlite DB file, templates directory
    pub base_dir: Option<String>,
    /// Url to access the website via a web browser, e.g. http://localhost:3003
    pub app_url: String,
}

impl ServerSettings {
    pub fn address(&self) -> String {
        format!("0.0.0.0:{}", self.port)
    }
}

pub fn is_develop() -> bool {
    // debug_assertions is the recommended way to check if we are in 'dev' mode
    cfg!(debug_assertions)
}

#[derive(serde::Deserialize, Clone)]
pub enum LogMode {
    All,
    Console,
    File,
}

#[derive(serde::Deserialize, Clone, Debug)]
pub enum Level {
    Error,
    Warn,
    Info,
    Debug,
    Trace,
}

impl Display for Level {
    fn fmt(&self, f: &mut Formatter<'_>) -> Result {
        let level = match self {
            Level::Error => "error",
            Level::Warn => "warn",
            Level::Info => "info",
            Level::Debug => "debug",
            Level::Trace => "trace",
        };
        write!(f, "{}", level)
    }
}

#[derive(serde::Deserialize, Clone)]
pub struct LoggingSettings {
    /// Console (default) | File
    pub mode: LogMode,
    ///  Off | Error | Warn | Info (default) | Debug | Trace
    pub level: Level,
    /// Max number of temp logfiles to retain
    pub directory: Option<String>,
    pub filename: Option<String>,
    pub max_file_count: Option<i64>,
    /// Max logfile size in MB
    pub max_file_size: Option<usize>,
}

impl LoggingSettings {
    pub fn new(mode: LogMode, level: Level) -> Self {
        LoggingSettings {
            mode,
            level,
            directory: None,
            filename: None,
            max_file_count: None,
            max_file_size: None,
        }
    }

    pub fn with_directory(mut self, directory: String) -> Self {
        self.directory = Some(directory);
        self
    }
}

#[derive(serde::Deserialize, Clone)]
pub struct MailSettings {
    pub port: u16,
    pub host: String,
    pub starttls: bool, //SmtpTransport::starttls_relay(host) vs SmtpTransport::builder_dangerous(host).port(port)
    pub username: String,
    pub password: String,
    pub from: String,
}
#[derive(serde::Deserialize, Clone)]
pub struct TelegramSettings {
    pub token: Option<String>,
}

#[derive(serde::Deserialize, Clone, Default)]
pub struct BackupSettings {
    pub enabled: bool,
    pub cron: String,
    pub path: String,
    pub filename: String,
}

#[cfg(test)]
mod tests {
    use super::SendSettings;

    #[test]
    fn test_retry_delay_doubles() {
        let s = SendSettings {
            max_attempts: 4,
            retry_delay_minutes: 10,
        };
        let mins = |n| (s.retry_at(n) - chrono::Utc::now().naive_utc()).num_minutes();
        assert!((9..=10).contains(&mins(1)));
        assert!((19..=20).contains(&mins(2)));
        assert!((39..=40).contains(&mins(3)));
        assert_eq!(
            SendSettings {
                max_attempts: 0,
                ..s
            }
            .attempts(),
            1
        );
    }
}
