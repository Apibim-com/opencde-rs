use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::{
    query::{FieldKind, query_fields},
    validate::{Check, Validate, ValidationError},
};

open_enum! {
    /// Something the user may do with a comment.
    CommentAction {
        /// Change it.
        Update = "update",
        /// Delete it.
        Delete = "delete",
    }
}

query_fields! {
    /// Fields of comments in `$filter` and `$orderby`.
    CommentField {
        /// Who wrote it.
        Author = "author", Some(FieldKind::Text), false;
        /// When it was written.
        Date = "date", Some(FieldKind::DateTime), true;
    }
}

/// A comment on a topic.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Comment {
    /// Identifier.
    pub guid: String,
    /// When it was written.
    #[serde(with = "time::serde::rfc3339")]
    pub date: OffsetDateTime,
    /// Who wrote it.
    pub author: String,
    /// Text. Empty only if there is a viewpoint.
    pub comment: String,
    /// Identifier of the topic.
    pub topic_guid: String,
    /// View of the model that belongs to the comment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viewpoint_guid: Option<String>,
    /// When it was changed.
    #[serde(
        default,
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    pub modified_date: Option<OffsetDateTime>,
    /// Who changed it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modified_author: Option<String>,
    /// What the user may do, where it differs from [`Extensions`](super::Extensions).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authorization: Option<CommentAuthorization>,
}

/// What the user may do with a comment.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommentAuthorization {
    /// Allowed actions.
    #[serde(
        default,
        deserialize_with = "crate::serde_helpers::optional_list",
        skip_serializing_if = "Option::is_none"
    )]
    pub comment_actions: Option<Vec<CommentAction>>,
}

/// The fields of a comment that a client chooses. A change replaces all of them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommentUpdate {
    /// Text.
    pub comment: String,
    /// View of the model that belongs to the comment.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub viewpoint_guid: Option<String>,
}

impl Validate for CommentUpdate {
    fn validate(&self) -> Result<(), ValidationError> {
        let mut check = Check::default();
        check.that(
            !self.comment.trim().is_empty() || self.viewpoint_guid.is_some(),
            "comment",
            "must not be empty without a viewpoint",
        );
        check.finish()
    }
}

/// Request to write a comment.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommentCreate {
    /// Identifier chosen by the client. If it exists already, the answer is 409.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guid: Option<String>,
    /// All other fields.
    #[serde(flatten)]
    pub fields: CommentUpdate,
}

impl Validate for CommentCreate {
    fn validate(&self) -> Result<(), ValidationError> {
        self.fields.validate()
    }
}
