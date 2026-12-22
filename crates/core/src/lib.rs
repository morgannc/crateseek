//! Core domain: session, peers, searches, transfers, shares, library, scoring and DB.

#![forbid(unsafe_code)]

mod error;
mod peer;
mod session;
mod share;

pub use error::CoreError;
pub use session::{ClientConfig, Session, SessionEvent};
pub use share::{DEFAULT_SEARCH_RESULT_LIMIT, ShareIndex};
