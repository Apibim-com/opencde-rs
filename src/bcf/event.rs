use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::query::{FieldKind, query_fields};

open_enum! {
    /// What happened to a topic.
    TopicEventType {
        /// The topic was created.
        TopicCreated = "topic_created",
        /// New title.
        TitleUpdated = "title_updated",
        /// New description.
        DescriptionUpdated = "description_updated",
        /// No description any more.
        DescriptionRemoved = "description_removed",
        /// New status.
        StatusUpdated = "status_updated",
        /// New type.
        TypeUpdated = "type_updated",
        /// New priority.
        PriorityUpdated = "priority_updated",
        /// No priority any more.
        PriorityRemoved = "priority_removed",
        /// New due date.
        DueDateUpdated = "due_date_updated",
        /// No due date any more.
        DueDateRemoved = "due_date_removed",
        /// Assigned to a user.
        AssignedToUpdated = "assigned_to_updated",
        /// Assigned to nobody any more.
        AssignedToRemoved = "assigned_to_removed",
        /// A label was added.
        LabelAdded = "label_added",
        /// A label was removed.
        LabelRemoved = "label_removed",
        /// A stage was added.
        StageAdded = "stage_added",
        /// New stage.
        StageUpdated = "stage_updated",
        /// No stage any more.
        StageRemoved = "stage_removed",
    }
}

open_enum! {
    /// What happened to a comment.
    CommentEventType {
        /// The comment was created.
        CommentCreated = "comment_created",
        /// New text.
        CommentTextUpdated = "comment_text_updated",
        /// New viewpoint.
        ViewpointUpdated = "viewpoint_updated",
        /// No viewpoint any more.
        ViewpointRemoved = "viewpoint_removed",
    }
}

query_fields! {
    /// Fields of topic events in `$filter` and `$orderby`.
    TopicEventField {
        /// Identifier of the topic.
        TopicGuid = "topic_guid", Some(FieldKind::Text), false;
        /// Who did it.
        Author = "author", Some(FieldKind::Text), false;
        /// What happened.
        Type = "type", Some(FieldKind::Text), false;
        /// When it happened.
        Date = "date", Some(FieldKind::DateTime), true;
    }
}

query_fields! {
    /// Fields of comment events in `$filter` and `$orderby`.
    CommentEventField {
        /// Identifier of the comment.
        CommentGuid = "comment_guid", Some(FieldKind::Text), false;
        /// Identifier of the topic.
        TopicGuid = "topic_guid", Some(FieldKind::Text), false;
        /// Who did it.
        Author = "author", Some(FieldKind::Text), false;
        /// What happened.
        Type = "type", Some(FieldKind::Text), false;
        /// When it happened.
        Date = "date", Some(FieldKind::DateTime), true;
    }
}

/// One change. `T` is [`TopicEventType`] or [`CommentEventType`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct EventAction<T> {
    /// What changed.
    #[serde(rename = "type")]
    pub kind: T,
    /// The new value, or the removed one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<String>,
}

/// Changes of a topic made at the same time.
///
/// The specification calls the list `actions` in the schema and `events` in its examples. This type
/// reads both and writes the one from the schema.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct TopicEvent {
    /// Identifier of the topic.
    pub topic_guid: String,
    /// When it happened.
    #[serde(with = "time::serde::rfc3339")]
    pub date: OffsetDateTime,
    /// Who did it.
    pub author: String,
    /// What happened.
    #[serde(
        default,
        alias = "events",
        deserialize_with = "crate::serde_helpers::list"
    )]
    pub actions: Vec<EventAction<TopicEventType>>,
}

/// Changes of a comment made at the same time. See [`TopicEvent`] about the name of the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CommentEvent {
    /// Identifier of the comment.
    pub comment_guid: String,
    /// Identifier of the topic.
    pub topic_guid: String,
    /// When it happened.
    #[serde(with = "time::serde::rfc3339")]
    pub date: OffsetDateTime,
    /// Who did it.
    pub author: String,
    /// What happened.
    #[serde(
        default,
        alias = "events",
        deserialize_with = "crate::serde_helpers::list"
    )]
    pub actions: Vec<EventAction<CommentEventType>>,
}
