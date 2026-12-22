//! External metadata providers, cache, news and followed artists.

#![forbid(unsafe_code)]

mod cache;
mod error;
mod extensions;
mod genres;
mod http;
mod matching;
mod model;
mod provider;
mod providers;
mod service;

pub use cache::{CacheKind, DiskCache, cache_key};
pub use error::MetadataError;
pub use genres::{Genre, map_genre, map_genres};
pub use http::{DEFAULT_MIN_INTERVAL, DEFAULT_TIMEOUT, HttpClient, MAX_RESPONSE_BYTES, USER_AGENT};
pub use matching::{
    DURATION_TOLERANCE_SECS, MATCH_THRESHOLD, ParsedFilename, match_track, normalize_artist,
    normalize_text, normalize_title, parse_filename, similarity,
};
pub use model::{CoverArt, CoverRef, GenreInfo, MatchResult, Release, TrackCandidate, TrackQuery};
pub use provider::{MetadataProvider, ProviderCapabilities};
pub use providers::*;
pub use service::{CoverImage, MetadataConfig, MetadataService};
