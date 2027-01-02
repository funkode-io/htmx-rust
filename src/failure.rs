use std::fmt;

use actionable_error::{Error, ErrorKind, ErrorStatus};
use axum::http::StatusCode;

/// What a controller returns in the place of its resource, with the whole error of the use
/// case that failed: `?` makes one from an [`Error`], and `Debug` prints all the error holds,
/// for a developer. It is found at no URL, so it is no [`Resource`](crate::Resource). It gives
/// no related URL yet, and it is never a rejected form.
///
/// What a user may be shown of it is a [`PublicFailure`].
///
/// ```
/// use htmx_rust::{Failure, actionable_error::{Error, ErrorKind, ErrorStatus}};
///
/// fn find_doctor(doctor: u64) -> Result<&'static str, Error> {
///     Err(Error::not_found(format!("doctor {doctor} was not found")).with_operation("find_doctor"))
/// }
///
/// fn name_of_doctor(doctor: u64) -> Result<&'static str, Failure> {
///     Ok(find_doctor(doctor)?)
/// }
///
/// let failure = name_of_doctor(99).unwrap_err();
///
/// assert_eq!(failure.status_code(), 404);
/// assert_eq!(failure.kind(), ErrorKind::NotFound);
/// assert_eq!(failure.error_status(), ErrorStatus::Permanent);
/// assert!(format!("{failure:?}").contains("find_doctor"));
/// ```
#[derive(Debug)]
pub struct Failure {
    error: Error,
}

impl Failure {
    /// The kind of the error.
    pub fn kind(&self) -> ErrorKind {
        self.error.kind()
    }

    /// Whether the same request is worth sending again: not when the error is permanent, after
    /// the wait the use case gave when it is temporary, and later when every retry already made
    /// failed.
    ///
    /// ```
    /// use std::time::Duration;
    ///
    /// use htmx_rust::{Failure, actionable_error::{Error, ErrorStatus}};
    ///
    /// let in_a_minute = Duration::from_secs(60);
    /// let failure = Failure::from(Error::unavailable("the clinic is closed").with_retry_after(in_a_minute));
    ///
    /// assert_eq!(failure.error_status(), ErrorStatus::Temporary { retry_after: Some(in_a_minute) });
    /// ```
    pub fn error_status(&self) -> ErrorStatus {
        self.error.status()
    }

    /// The status of the answer to a request whose use case gave this failure, which the kind
    /// of its error decides:
    ///
    /// | Kind of the error | Status |
    /// | --- | --- |
    /// | `InvalidInput` | `400` |
    /// | `Unauthorized` | `401` |
    /// | `Forbidden` | `403` |
    /// | `NotFound` | `404` |
    /// | `Conflict` | `409` |
    /// | `BusinessRuleViolation` | `422` |
    /// | `RateLimited` | `429` |
    /// | `Internal` | `500` |
    /// | `Unavailable`, `Busy` | `503` |
    ///
    /// HTTP requires a `WWW-Authenticate` header of an answer of `401`: "The server generating
    /// a 401 response MUST send a WWW-Authenticate header field (Section 11.6.1) containing at
    /// least one challenge applicable to the target resource"
    /// ([RFC 9110, section 15.5.2](https://www.rfc-editor.org/rfc/rfc9110.html#section-15.5.2)).
    /// The library adds none, because it does not know how the app signs in: the layer of the
    /// app that signs in adds it to each `401`.
    pub fn status_code(&self) -> StatusCode {
        match self.error.kind() {
            ErrorKind::InvalidInput => StatusCode::BAD_REQUEST,
            ErrorKind::Unauthorized => StatusCode::UNAUTHORIZED,
            ErrorKind::Forbidden => StatusCode::FORBIDDEN,
            ErrorKind::NotFound => StatusCode::NOT_FOUND,
            ErrorKind::Conflict => StatusCode::CONFLICT,
            ErrorKind::BusinessRuleViolation => StatusCode::UNPROCESSABLE_ENTITY,
            ErrorKind::RateLimited => StatusCode::TOO_MANY_REQUESTS,
            ErrorKind::Internal => StatusCode::INTERNAL_SERVER_ERROR,
            ErrorKind::Unavailable | ErrorKind::Busy => StatusCode::SERVICE_UNAVAILABLE,
        }
    }
}

impl From<Error> for Failure {
    fn from(error: Error) -> Self {
        Self { error }
    }
}

/// The part of a [`Failure`] that may be disclosed to a user: what its error displays
/// (`Display`), which holds nothing of an internal error, the kind of the error, and whether
/// and when to retry. It holds nothing of the cause, so `Debug` prints all it holds.
///
/// ```
/// use htmx_rust::{Failure, PublicFailure, actionable_error::{Error, ErrorKind, ErrorStatus}};
///
/// let no_row = Error::internal("no row for doctor 7 in table doctors").with_operation("find_doctor");
///
/// let public_failure = PublicFailure::from(Failure::from(no_row));
///
/// assert_eq!(public_failure.to_string(), "Internal server error");
/// assert_eq!(public_failure.kind(), ErrorKind::Internal);
/// assert_eq!(public_failure.error_status(), ErrorStatus::Permanent);
/// assert_eq!(
///     format!("{public_failure:?}"),
///     "PublicFailure { kind: \u{1F4A5} Internal Error, error_status: \u{1F6D1} Permanent, \
///      retry_after: None, displays: \"Internal server error\" }"
/// );
/// ```
///
/// No way leads from it to what the error holds for a developer:
///
/// ```compile_fail,E0599
/// use htmx_rust::{Failure, PublicFailure, actionable_error::Error};
///
/// let no_row = Error::internal("no row for doctor 7 in table doctors");
///
/// PublicFailure::from(Failure::from(no_row)).message();
/// ```
#[derive(Clone, PartialEq, Eq)]
pub struct PublicFailure {
    kind: ErrorKind,
    error_status: ErrorStatus,
    what_the_error_displays: String,
}

impl PublicFailure {
    /// The kind of the error, which says what a user can do about it.
    pub fn kind(&self) -> ErrorKind {
        self.kind
    }

    /// Whether the same request is worth sending again: not when the error is permanent, after
    /// the wait the use case gave when it is temporary, and later when every retry already made
    /// failed.
    pub fn error_status(&self) -> ErrorStatus {
        self.error_status
    }
}

impl From<Failure> for PublicFailure {
    fn from(failure: Failure) -> Self {
        Self {
            kind: failure.error.kind(),
            error_status: failure.error.status(),
            what_the_error_displays: failure.error.to_string(),
        }
    }
}

impl fmt::Display for PublicFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(&self.what_the_error_displays)
    }
}

impl fmt::Debug for PublicFailure {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        let retry_after = match self.error_status {
            ErrorStatus::Temporary { retry_after } => retry_after,
            ErrorStatus::Permanent | ErrorStatus::RetryExhausted => None,
        };
        formatter
            .debug_struct("PublicFailure")
            .field("kind", &self.kind)
            .field("error_status", &self.error_status)
            .field("retry_after", &retry_after)
            .field("displays", &self.what_the_error_displays)
            .finish()
    }
}
