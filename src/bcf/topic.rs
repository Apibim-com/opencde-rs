use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::{
    query::{FieldKind, query_fields},
    validate::{Check, Validate, ValidationError},
};

open_enum! {
    /// Something the user may do with a topic.
    TopicAction {
        /// Change the topic.
        Update = "update",
        /// Change the BIM snippet.
        UpdateBimSnippet = "updateBimSnippet",
        /// Change the related topics.
        UpdateRelatedTopics = "updateRelatedTopics",
        /// Change the linked documents.
        UpdateDocumentReferences = "updateDocumentReferences",
        /// Change the list of models.
        UpdateFiles = "updateFiles",
        /// Write a comment.
        CreateComment = "createComment",
        /// Add a viewpoint.
        CreateViewpoint = "createViewpoint",
        /// Delete the topic.
        Delete = "delete",
    }
}

query_fields! {
    /// Fields of topics in `$filter` and `$orderby`.
    TopicField {
        /// Who created the topic.
        CreationAuthor = "creation_author", Some(FieldKind::Text), false;
        /// Who changed it last.
        ModifiedAuthor = "modified_author", Some(FieldKind::Text), false;
        /// Who has to act.
        AssignedTo = "assigned_to", Some(FieldKind::Text), false;
        /// Stage of the project.
        Stage = "stage", Some(FieldKind::Text), false;
        /// Status.
        TopicStatus = "topic_status", Some(FieldKind::Text), false;
        /// Type.
        TopicType = "topic_type", Some(FieldKind::Text), false;
        /// When it was created.
        CreationDate = "creation_date", Some(FieldKind::DateTime), true;
        /// When the topic, a comment or a viewpoint changed last.
        ModifiedDate = "modified_date", Some(FieldKind::DateTime), true;
        /// Labels.
        Labels = "labels", Some(FieldKind::TextList), false;
        /// Priority.
        Priority = "priority", Some(FieldKind::Text), false;
        /// Number for people. Only for sorting.
        ServerAssignedId = "server_assigned_id", None, true;
        /// Position chosen by a client. Only for sorting. Deprecated in the specification.
        Index = "index", None, true;
    }
}

/// An issue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Topic {
    /// Identifier.
    pub guid: String,
    /// Number for people, unique in the project. Only the server chooses it.
    pub server_assigned_id: String,
    /// Type, from [`Extensions::topic_type`](super::Extensions::topic_type).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topic_type: Option<String>,
    /// Status, from [`Extensions::topic_status`](super::Extensions::topic_status).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topic_status: Option<String>,
    /// Addresses of related pages.
    #[serde(
        default,
        deserialize_with = "crate::serde_helpers::optional_list",
        skip_serializing_if = "Option::is_none"
    )]
    pub reference_links: Option<Vec<String>>,
    /// Title.
    pub title: String,
    /// Priority, from [`Extensions::priority`](super::Extensions::priority).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<String>,
    /// Position. Deprecated in the specification.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<i64>,
    /// Labels, from [`Extensions::topic_label`](super::Extensions::topic_label).
    #[serde(
        default,
        deserialize_with = "crate::serde_helpers::optional_list",
        skip_serializing_if = "Option::is_none"
    )]
    pub labels: Option<Vec<String>>,
    /// When it was created.
    #[serde(with = "time::serde::rfc3339")]
    pub creation_date: OffsetDateTime,
    /// Who created it.
    pub creation_author: String,
    /// When the topic, a comment or a viewpoint changed last.
    #[serde(
        default,
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    pub modified_date: Option<OffsetDateTime>,
    /// Who changed it last.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub modified_author: Option<String>,
    /// Who has to act, from [`Extensions::users`](super::Extensions::users).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assigned_to: Option<String>,
    /// Stage, from [`Extensions::stage`](super::Extensions::stage).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage: Option<String>,
    /// Description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Additional data in another format.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bim_snippet: Option<BimSnippet>,
    /// When the issue has to be solved.
    #[serde(
        default,
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    pub due_date: Option<OffsetDateTime>,
    /// What the user may do, where it differs from [`Extensions`](super::Extensions).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authorization: Option<TopicAuthorization>,
}

/// What the user may do with a topic.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TopicAuthorization {
    /// Allowed actions.
    #[serde(
        default,
        deserialize_with = "crate::serde_helpers::optional_list",
        skip_serializing_if = "Option::is_none"
    )]
    pub topic_actions: Option<Vec<TopicAction>>,
    /// Statuses the user may choose.
    #[serde(
        default,
        deserialize_with = "crate::serde_helpers::optional_list",
        skip_serializing_if = "Option::is_none"
    )]
    pub topic_status: Option<Vec<String>>,
}

/// The fields of a topic that a client chooses. A change replaces all of them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TopicUpdate {
    /// Type.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topic_type: Option<String>,
    /// Status.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub topic_status: Option<String>,
    /// Addresses of related pages.
    #[serde(
        default,
        deserialize_with = "crate::serde_helpers::optional_list",
        skip_serializing_if = "Option::is_none"
    )]
    pub reference_links: Option<Vec<String>>,
    /// Title.
    pub title: String,
    /// Priority.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub priority: Option<String>,
    /// Position. Deprecated in the specification.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub index: Option<i64>,
    /// Labels.
    #[serde(
        default,
        deserialize_with = "crate::serde_helpers::optional_list",
        skip_serializing_if = "Option::is_none"
    )]
    pub labels: Option<Vec<String>>,
    /// Who has to act.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub assigned_to: Option<String>,
    /// Stage.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub stage: Option<String>,
    /// Description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
    /// Additional data in another format.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub bim_snippet: Option<BimSnippet>,
    /// When the issue has to be solved.
    #[serde(
        default,
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    pub due_date: Option<OffsetDateTime>,
}

impl Validate for TopicUpdate {
    fn validate(&self) -> Result<(), ValidationError> {
        let mut check = Check::default();
        check.not_empty(&self.title, "title");
        check.finish()
    }
}

/// Request to create a topic.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TopicCreate {
    /// Identifier chosen by the client. If it exists already, the answer is 409.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guid: Option<String>,
    /// All other fields.
    #[serde(flatten)]
    pub fields: TopicUpdate,
}

impl Validate for TopicCreate {
    fn validate(&self) -> Result<(), ValidationError> {
        self.fields.validate()
    }
}

/// Additional data in another format, such as a list of clashes.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct BimSnippet {
    /// Type, from [`Extensions::snippet_type`](super::Extensions::snippet_type).
    pub snippet_type: String,
    /// Whether the data is on another server.
    pub is_external: bool,
    /// Where the data is.
    pub reference: String,
    /// Where the schema of the data is.
    pub reference_schema: String,
}

/// A link to another topic of the project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RelatedTopic {
    /// Identifier of the other topic.
    pub related_topic_guid: String,
}
