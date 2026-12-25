use serde::{Deserialize, Serialize};
use time::OffsetDateTime;

use crate::validate::{Check, Validate, ValidationError};

/// A model that belongs to a topic.
///
/// The specification calls the name `filename` in the schema and `file_name` in its examples. This
/// type reads both and writes the one from the schema.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct File {
    /// `GlobalId` of the `IfcProject` in the file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ifc_project: Option<String>,
    /// `GlobalId` of the part of the building in the file.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub ifc_spatial_structure_element: Option<String>,
    /// Name of the file.
    #[serde(default, alias = "file_name", skip_serializing_if = "Option::is_none")]
    pub filename: Option<String>,
    /// Date of the file.
    #[serde(
        default,
        with = "time::serde::rfc3339::option",
        skip_serializing_if = "Option::is_none"
    )]
    pub date: Option<OffsetDateTime>,
    /// Where the file is. See [`bcf_reference`](crate::documents::bcf_reference).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub reference: Option<String>,
}

/// A model of the project that a topic can use.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ProjectFile {
    /// What to show to the user. All files of a project have the same fields.
    #[serde(default, deserialize_with = "crate::serde_helpers::list")]
    pub display_information: Vec<DisplayField>,
    /// The file, ready to be added to a topic.
    #[serde(default)]
    pub file: File,
}

/// A name and a value to show in a table.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DisplayField {
    /// Title of the column.
    pub field_display_name: String,
    /// Value.
    pub field_value: String,
}

/// A document that was uploaded through BCF API.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Document {
    /// Identifier.
    pub guid: String,
    /// Name of the file.
    pub filename: String,
}

/// A link from a topic to a document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentReference {
    /// Identifier of the link.
    pub guid: String,
    /// Where it points.
    #[serde(flatten)]
    pub fields: DocumentReferenceUpdate,
}

/// The fields of a link that a client chooses. A change replaces all of them.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentReferenceUpdate {
    /// Identifier of a [`Document`] in the same project.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document_guid: Option<String>,
    /// Address of a document somewhere else.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub url: Option<String>,
    /// Description.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub description: Option<String>,
}

impl Validate for DocumentReferenceUpdate {
    fn validate(&self) -> Result<(), ValidationError> {
        let mut check = Check::default();
        check.that(
            self.document_guid.is_some() != self.url.is_some(),
            "url",
            "exactly one of url and document_guid must be present",
        );
        check.finish()
    }
}

/// Request to link a document.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentReferenceCreate {
    /// Identifier chosen by the client. If it exists already, the answer is 409.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub guid: Option<String>,
    /// All other fields.
    #[serde(flatten)]
    pub fields: DocumentReferenceUpdate,
}

impl Validate for DocumentReferenceCreate {
    fn validate(&self) -> Result<(), ValidationError> {
        self.fields.validate()
    }
}
