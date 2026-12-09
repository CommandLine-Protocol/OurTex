//! A single error type carrying a message, an optional hint and a process exit code.

use std::fmt;

/// Exit code for failed compilations and runtime failures.
pub const EXIT_FAILURE: i32 = 1;
/// Exit code for usage problems and missing dependencies.
pub const EXIT_SETUP: i32 = 2;

#[derive(Debug)]
pub struct Error {
    pub message: String,
    pub hint: Option<String>,
    pub code: i32,
}

pub type Result<T> = std::result::Result<T, Error>;

impl Error {
    /// Bad input from the user (missing file, wrong arguments, ...).
    pub fn usage(message: impl Into<String>) -> Self {
        Self::new(message, EXIT_SETUP)
    }

    /// A required external tool is not installed.
    pub fn missing(message: impl Into<String>) -> Self {
        Self::new(message, EXIT_SETUP)
    }

    /// Something ran and failed (compilation error, I/O error, ...).
    pub fn failed(message: impl Into<String>) -> Self {
        Self::new(message, EXIT_FAILURE)
    }

    fn new(message: impl Into<String>, code: i32) -> Self {
        Self {
            message: message.into(),
            hint: None,
            code,
        }
    }

    pub fn with_hint(mut self, hint: impl Into<String>) -> Self {
        self.hint = Some(hint.into());
        self
    }
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(&self.message)
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Error::failed(e.to_string())
    }
}
