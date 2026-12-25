//! Types, validation and query parsing for the [buildingSMART openCDE APIs][opencde].
//!
//! | Module | Specification |
//! |---|---|
//! | [`foundation`] | Foundation API 1.1: versions, authentication information, current user |
//! | [`documents`] | Documents API 1.0: choosing, downloading and uploading documents |
//! | [`bcf`] | BCF API 3.0: topics, comments, viewpoints |
//! | [`query`] | `$filter`, `$orderby`, `$top` and `$skip`, as BCF API uses them |
//!
//! The crate contains no HTTP server or client and no storage, so it works with any of them.
//! It is meant for both sides of the API.
//!
//! # Reading and checking a request
//!
//! Types accept unknown fields, as the Foundation API requires. Rules that a type cannot express
//! are checked by [`Validate`]:
//!
//! ```
//! use opencde::{Validate, documents::SelectDocuments};
//!
//! let request: SelectDocuments = serde_json::from_str(
//!     r#"{ "callback": { "url": "http://localhost:8080/done", "expires_in": 3600 } }"#,
//! )?;
//! request.validate()?;
//! assert!(request.callback.is_loopback());
//! # Ok::<(), Box<dyn std::error::Error>>(())
//! ```
//!
//! # Filters without injection
//!
//! A filter becomes a tree of known fields and plain values. Pass the values to a database as
//! parameters, never as text:
//!
//! ```
//! use opencde::{bcf::TopicField, query::{Filter, Operator, Query, Value}};
//!
//! let query = Query::<TopicField>::parse("$filter=topic_status eq 'Open'&$top=20")?;
//! assert_eq!(
//!     query.filter,
//!     Some(Filter::Compare {
//!         field: TopicField::TopicStatus,
//!         operator: Operator::Equal,
//!         value: Value::Text("Open".into()),
//!     }),
//! );
//! assert_eq!(query.top, Some(20));
//! # Ok::<(), opencde::query::QueryError>(())
//! ```
//!
//! [opencde]: https://github.com/buildingSMART/OpenCDE-API

#[macro_use]
mod macros;

pub mod bcf;
pub mod documents;
pub mod foundation;
pub mod query;
mod serde_helpers;
mod validate;

pub use serde_helpers::Base64;
pub use validate::{Validate, ValidationError, Violation};

/// Compiles the example in the README.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
