
use std::fmt;

pub type Result<T> = std::result::Result<T, AppError>;

#[derive(Debug, Clone)]
pub struct AppError {
    pub code: String,
    pub message: String,
}

impl AppError {
    pub fn new(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self {
            code: code.into(),
            message: message.into(),
        }
    }

    pub fn msg(message: impl Into<String>) -> Self {
        Self::new("generic", message)
    }

    pub fn io(context: impl fmt::Display, error: impl fmt::Display) -> Self {
        Self::new("io", format!("{context}: {error}"))
    }

    pub fn http(context: impl fmt::Display, error: impl fmt::Display) -> Self {
        Self::new("http", format!("{context}: {error}"))
    }

    pub fn auth(code: impl Into<String>, message: impl Into<String>) -> Self {
        Self::new(code, message)
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::new("not_found", message)
    }

    pub fn cancelled() -> Self {
        Self::new("cancelled", "Operation cancelled")
    }

    pub fn cancelled_at() -> Self {
        Self::new("cancelled", "Операция отменена пользователем")
    }

    pub fn is_cancelled(&self) -> bool {
        self.code == "cancelled"
    }

    pub fn log_line(&self) -> String {
        if self.code == "generic" {
            self.message.clone()
        } else {
            format!("[{}] {}", self.code, self.message)
        }
    }
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        write!(f, "{}", self.message)
    }
}

impl std::error::Error for AppError {}

impl serde::Serialize for AppError {
    fn serialize<S>(&self, serializer: S) -> std::result::Result<S::Ok, S::Error>
    where
        S: serde::Serializer,
    {
        if self.code == "generic" {
            serializer.serialize_str(&self.message)
        } else {
            serializer.serialize_str(&format!("{}|{}", self.code, self.message))
        }
    }
}

impl From<std::io::Error> for AppError {
    fn from(value: std::io::Error) -> Self {
        Self::new("io", value.to_string())
    }
}

impl From<serde_json::Error> for AppError {
    fn from(value: serde_json::Error) -> Self {
        Self::new("json", format!("Ошибка разбора данных: {value}"))
    }
}

impl From<reqwest::Error> for AppError {
    fn from(value: reqwest::Error) -> Self {
        let message = if value.is_timeout() {
            "Сервер не ответил вовремя. Проверьте интернет-соединение.".to_string()
        } else if value.is_connect() {
            format!("Не удалось подключиться к серверу: {value}")
        } else {
            format!("Сетевая ошибка: {value}")
        };
        Self::new("http", message)
    }
}

impl From<rusqlite::Error> for AppError {
    fn from(value: rusqlite::Error) -> Self {
        Self::new("db", format!("Ошибка базы данных: {value}"))
    }
}

impl From<zip::result::ZipError> for AppError {
    fn from(value: zip::result::ZipError) -> Self {
        Self::new("zip", format!("Ошибка архива: {value}"))
    }
}

impl From<anyhow::Error> for AppError {
    fn from(value: anyhow::Error) -> Self {
        Self::new("generic", value.to_string())
    }
}

impl From<tokio::task::JoinError> for AppError {
    fn from(value: tokio::task::JoinError) -> Self {
        Self::new("task", format!("Фоновая задача завершилась с ошибкой: {value}"))
    }
}

impl From<keyring::Error> for AppError {
    fn from(value: keyring::Error) -> Self {
        Self::new(
            "keyring",
            format!("Системное хранилище паролей недоступно: {value}"),
        )
    }
}

pub trait Context<T> {
    fn context(self, context: impl fmt::Display) -> Result<T>;
}

impl<T, E: fmt::Display> Context<T> for std::result::Result<T, E> {
    fn context(self, context: impl fmt::Display) -> Result<T> {
        self.map_err(|error| AppError::msg(format!("{context}: {error}")))
    }
}

impl<T> Context<T> for Option<T> {
    fn context(self, context: impl fmt::Display) -> Result<T> {
        self.ok_or_else(|| AppError::msg(context.to_string()))
    }
}
