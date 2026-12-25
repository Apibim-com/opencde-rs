use serde::{Deserialize, Serialize};

use super::{CommentAction, TopicAction};
use crate::validate::{Check, Validate, ValidationError};

open_enum! {
    /// Something the user may do in a project.
    ProjectAction {
        /// Change the project.
        Update = "update",
        /// Create a topic.
        CreateTopic = "createTopic",
        /// Upload a document.
        CreateDocument = "createDocument",
    }
}

/// A project that contains topics.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Project {
    /// Identifier. Any text.
    pub project_id: String,
    /// Name.
    pub name: String,
    /// What the user may do.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub authorization: Option<ProjectAuthorization>,
}

/// What the user may do in a project.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectAuthorization {
    /// Allowed actions.
    #[serde(
        default,
        deserialize_with = "crate::serde_helpers::optional_list",
        skip_serializing_if = "Option::is_none"
    )]
    pub project_actions: Option<Vec<ProjectAction>>,
}

/// Request to change a project.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectUpdate {
    /// New name.
    pub name: String,
}

impl Validate for ProjectUpdate {
    fn validate(&self) -> Result<(), ValidationError> {
        let mut check = Check::default();
        check.not_empty(&self.name, "name");
        check.finish()
    }
}

/// Values that can be used in a project, and what the user may do by default.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Extensions {
    /// Types of topics.
    #[serde(deserialize_with = "crate::serde_helpers::list")]
    pub topic_type: Vec<String>,
    /// Statuses of topics.
    #[serde(deserialize_with = "crate::serde_helpers::list")]
    pub topic_status: Vec<String>,
    /// Labels.
    #[serde(deserialize_with = "crate::serde_helpers::list")]
    pub topic_label: Vec<String>,
    /// Types of BIM snippets.
    #[serde(deserialize_with = "crate::serde_helpers::list")]
    pub snippet_type: Vec<String>,
    /// Priorities.
    #[serde(deserialize_with = "crate::serde_helpers::list")]
    pub priority: Vec<String>,
    /// Identifiers of users, usually email addresses.
    #[serde(deserialize_with = "crate::serde_helpers::list")]
    pub users: Vec<String>,
    /// Stages of the project.
    #[serde(deserialize_with = "crate::serde_helpers::list")]
    pub stage: Vec<String>,
    /// Allowed actions in the project.
    #[serde(
        default,
        deserialize_with = "crate::serde_helpers::optional_list",
        skip_serializing_if = "Option::is_none"
    )]
    pub project_actions: Option<Vec<ProjectAction>>,
    /// Allowed actions on a topic that has no list of its own.
    #[serde(
        default,
        deserialize_with = "crate::serde_helpers::optional_list",
        skip_serializing_if = "Option::is_none"
    )]
    pub topic_actions: Option<Vec<TopicAction>>,
    /// Allowed actions on a comment that has no list of its own.
    #[serde(
        default,
        deserialize_with = "crate::serde_helpers::optional_list",
        skip_serializing_if = "Option::is_none"
    )]
    pub comment_actions: Option<Vec<CommentAction>>,
}
