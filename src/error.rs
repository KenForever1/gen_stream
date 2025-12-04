use std::fmt;
use warp::{http::StatusCode, Rejection, Reply};
use serde_json::{json};

#[derive(Debug)]
pub enum AppError {
    ConfigError(String),
    StreamError(String),
    ProcessError(String),
    IoError(std::io::Error),
    JsonError(serde_json::Error),
    NotFound(String),
    BadRequest(String),
    InternalError(String),
}

impl fmt::Display for AppError {
    fn fmt(&self, f: &mut fmt::Formatter) -> fmt::Result {
        match self {
            AppError::ConfigError(msg) => write!(f, "Configuration error: {}", msg),
            AppError::StreamError(msg) => write!(f, "Stream error: {}", msg),
            AppError::ProcessError(msg) => write!(f, "Process error: {}", msg),
            AppError::IoError(err) => write!(f, "IO error: {}", err),
            AppError::JsonError(err) => write!(f, "JSON error: {}", err),
            AppError::NotFound(msg) => write!(f, "Not found: {}", msg),
            AppError::BadRequest(msg) => write!(f, "Bad request: {}", msg),
            AppError::InternalError(msg) => write!(f, "Internal error: {}", msg),
        }
    }
}

impl std::error::Error for AppError {}

impl From<std::io::Error> for AppError {
    fn from(err: std::io::Error) -> Self {
        AppError::IoError(err)
    }
}

impl From<serde_json::Error> for AppError {
    fn from(err: serde_json::Error) -> Self {
        AppError::JsonError(err)
    }
}

impl warp::reject::Reject for AppError {}

pub async fn handle_rejection(err: Rejection) -> Result<impl Reply> {
    let code;
    let message;

    if err.is_not_found() {
        code = StatusCode::NOT_FOUND;
        message = "NOT_FOUND";
    } else if let Some(app_err) = err.find::<AppError>() {
        match app_err {
            AppError::BadRequest(msg) => {
                code = StatusCode::BAD_REQUEST;
                message = msg.as_str();
            }
            AppError::NotFound(msg) => {
                code = StatusCode::NOT_FOUND;
                message = msg.as_str();
            }
            _ => {
                code = StatusCode::INTERNAL_SERVER_ERROR;
                // err_string = app_err.to_string();
                // message = app_err_str;
                // todo
                message = "Internal server error";
            }
        }
    } else {
        code = StatusCode::INTERNAL_SERVER_ERROR;
        message = "INTERNAL_SERVER_ERROR";
    }

    let json = json!({
        "error": message,
        "status": code.as_u16()
    });

    Ok(warp::reply::with_status(warp::reply::json(&json), code))
}

pub type Result<T> = std::result::Result<T, AppError>;
