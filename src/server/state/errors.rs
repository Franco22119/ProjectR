use std::fmt;

#[derive(Debug)]
pub enum StateError {
    UserNotFound,
    UserAlreadyOnline,
    UserNotOnline,
    InternalError(String),
}

impl fmt::Display for StateError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            StateError::UserNotFound => write!(f, "User not found"),
            StateError::UserAlreadyOnline => write!(f, "User is already online"),
            StateError::UserNotOnline => write!(f, "User is not online"),
            StateError::InternalError(msg) => write!(f, "Internal error: {}", msg),
        }
    }
}
