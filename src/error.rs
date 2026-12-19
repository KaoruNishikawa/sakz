use std::fmt;

/// Errors returned by sakz.
#[derive(Debug)]
pub enum Error {
    /// Reading or writing a file failed.
    Io(std::io::Error),
    /// The output format, guessed from the file extension, is not supported.
    UnsupportedFormat(String),
    /// A value given by the caller is not valid, such as an unknown color name.
    InvalidArgument(String),
    /// Rendering or encoding the figure failed.
    Render(String),
}

impl fmt::Display for Error {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Error::Io(err) => write!(f, "I/O error: {err}"),
            Error::UnsupportedFormat(ext) => write!(f, "unsupported file format '{ext}'"),
            Error::InvalidArgument(msg) => write!(f, "invalid argument: {msg}"),
            Error::Render(msg) => write!(f, "rendering failed: {msg}"),
        }
    }
}

impl std::error::Error for Error {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Error::Io(err) => Some(err),
            _ => None,
        }
    }
}

impl From<std::io::Error> for Error {
    fn from(err: std::io::Error) -> Self {
        Error::Io(err)
    }
}

pub type Result<T> = std::result::Result<T, Error>;
