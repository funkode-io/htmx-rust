use axum::http::StatusCode;
use htmx_rust::actionable_error::ErrorKind;
use proptest::{prelude::Strategy, sample::select};

pub const STATUS_OF_EACH_KIND: [(ErrorKind, StatusCode); 10] = [
    (ErrorKind::InvalidInput, StatusCode::BAD_REQUEST),
    (ErrorKind::Unauthorized, StatusCode::UNAUTHORIZED),
    (ErrorKind::Forbidden, StatusCode::FORBIDDEN),
    (ErrorKind::NotFound, StatusCode::NOT_FOUND),
    (ErrorKind::Conflict, StatusCode::CONFLICT),
    (
        ErrorKind::BusinessRuleViolation,
        StatusCode::UNPROCESSABLE_ENTITY,
    ),
    (ErrorKind::RateLimited, StatusCode::TOO_MANY_REQUESTS),
    (ErrorKind::Internal, StatusCode::INTERNAL_SERVER_ERROR),
    (ErrorKind::Unavailable, StatusCode::SERVICE_UNAVAILABLE),
    (ErrorKind::Busy, StatusCode::SERVICE_UNAVAILABLE),
];

pub fn a_kind_and_its_status() -> impl Strategy<Value = (ErrorKind, StatusCode)> {
    select(STATUS_OF_EACH_KIND.to_vec())
}

pub const A_MESSAGE_THAT_HTML_READS_AS_TEXT: &str = "[a-z]{12,24}[a-z ]{0,24}";
