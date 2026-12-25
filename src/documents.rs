//! [Documents API 1.0](https://github.com/buildingSMART/documents-API/tree/release_1_0): choosing,
//! downloading and uploading documents.
//!
//! The user chooses documents on the server's own web page. The application only opens a browser and
//! waits for it to return:
//!
//! 1. The application sends [`SelectDocuments`] or [`UploadDocuments`].
//! 2. The server answers with an address. The application opens it in a browser.
//! 3. When the user is done, the server redirects the browser to
//!    [`CallbackLink::with_selected_documents`] or [`CallbackLink::with_upload_documents`].
//! 4. The application takes the address from the callback with [`selected_documents_url`] or
//!    [`upload_documents_url`] and transfers the files.

use std::{collections::HashSet, num::NonZeroU64, ops::RangeInclusive};

use serde::{Deserialize, Serialize};
use time::OffsetDateTime;
use url::{Host, Url};

use crate::{
    Base64,
    foundation::is_browser_target,
    validate::{Check, Validate, ValidationError},
};

const SELECTED_DOCUMENTS: &str = "selected_documents_url";
const UPLOAD_DOCUMENTS: &str = "upload_documents_url";
const BCF_SCHEME: &str = "open-cde-documents://";

/// Where the server sends the browser when the user is done.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CallbackLink {
    /// Address of the application.
    pub url: Url,
    /// How long the address is valid, in seconds.
    pub expires_in: u32,
}

impl CallbackLink {
    /// Whether the callback stays on the user's own computer.
    ///
    /// Any other address must belong to an application the server knows. Otherwise the server can be
    /// used to send people to a malicious site.
    #[must_use]
    pub fn is_loopback(&self) -> bool {
        is_browser_target(&self.url)
            && match self.url.host() {
                Some(Host::Domain(name)) => name == "localhost",
                Some(Host::Ipv4(address)) => address.is_loopback(),
                Some(Host::Ipv6(address)) => address.is_loopback(),
                None => false,
            }
    }

    /// The address to open after the user chose documents. Existing parameters stay.
    #[must_use]
    pub fn with_selected_documents(&self, url: &Url) -> Url {
        self.with(SELECTED_DOCUMENTS, url)
    }

    /// The address to open after the user described the files to upload. Existing parameters stay.
    #[must_use]
    pub fn with_upload_documents(&self, url: &Url) -> Url {
        self.with(UPLOAD_DOCUMENTS, url)
    }

    fn with(&self, name: &str, value: &Url) -> Url {
        let mut url = self.url.clone();
        url.query_pairs_mut().append_pair(name, value.as_str());
        url
    }

    fn check(&self, check: &mut Check) {
        check.that(
            is_browser_target(&self.url),
            "callback.url",
            "must be an http or https address without a user name",
        );
    }
}

/// Reads the address of the chosen documents from the callback that the application received.
#[must_use]
pub fn selected_documents_url(callback: &Url) -> Option<Url> {
    parameter(callback, SELECTED_DOCUMENTS)
}

/// Reads the address for upload instructions from the callback that the application received.
#[must_use]
pub fn upload_documents_url(callback: &Url) -> Option<Url> {
    parameter(callback, UPLOAD_DOCUMENTS)
}

fn parameter(url: &Url, name: &str) -> Option<Url> {
    // The last one counts: the server adds it after any parameters of the application.
    let (_, value) = url.query_pairs().filter(|(key, _)| key == name).last()?;
    Url::parse(&value).ok().filter(is_browser_target)
}

/// Request of `POST /select-documents`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectDocuments {
    /// Where to return.
    pub callback: CallbackLink,
    /// Value from an earlier exchange, so that the user continues in the same place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_context: Option<String>,
    /// File types the application can open, with the dot, such as `.ifc`.
    #[serde(
        default,
        deserialize_with = "crate::serde_helpers::optional_list",
        skip_serializing_if = "Option::is_none"
    )]
    pub supported_file_extensions: Option<Vec<String>>,
}

impl SelectDocuments {
    /// Whether the application can open a file with this name. Upper and lower case are the same.
    #[must_use]
    pub fn supports(&self, file_name: &str) -> bool {
        let Some(extensions) = &self.supported_file_extensions else {
            return true;
        };
        let name = file_name.to_lowercase();
        extensions.is_empty()
            || extensions
                .iter()
                .any(|extension| name.ends_with(&extension.to_lowercase()))
    }
}

impl Validate for SelectDocuments {
    fn validate(&self) -> Result<(), ValidationError> {
        let mut check = Check::default();
        self.callback.check(&mut check);
        for (index, extension) in self.supported_file_extensions.iter().flatten().enumerate() {
            check.that(
                extension.len() > 1 && extension.starts_with('.'),
                format!("supported_file_extensions[{index}]"),
                "must start with a dot",
            );
        }
        check.finish()
    }
}

/// Answer to [`SelectDocuments`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentDiscoverySession {
    /// Page to open in a browser. It should be random, valid once and only for a short time.
    pub select_documents_url: Url,
    /// How long the page is valid, in seconds.
    pub expires_in: u32,
}

/// The documents that the user chose.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SelectedDocuments {
    /// Value for later requests, so that the user continues in the same place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_context: Option<String>,
    /// One version of each chosen document.
    pub documents: Vec<DocumentVersion>,
}

/// All versions of one document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentVersions {
    /// The versions.
    pub documents: Vec<DocumentVersion>,
}

/// One version of a document.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentVersion {
    /// Addresses for further requests.
    pub links: DocumentVersionLinks,
    /// Version for people, in any format.
    pub version_number: String,
    /// Version for programs. Unique in the document, and higher for newer versions.
    pub version_index: i32,
    /// When the version was created.
    #[serde(with = "time::serde::rfc3339")]
    pub creation_date: OffsetDateTime,
    /// Code or name for people.
    pub title: String,
    /// The file.
    pub file_description: FileDescription,
    /// Identifier of the document, the same for all its versions.
    pub document_id: String,
}

impl Validate for DocumentVersion {
    fn validate(&self) -> Result<(), ValidationError> {
        let mut check = Check::default();
        check.not_empty(&self.version_number, "version_number");
        check.not_empty(&self.title, "title");
        check.not_empty(&self.file_description.name, "file_description.name");
        check.not_empty(&self.document_id, "document_id");
        check.finish()
    }
}

/// Addresses that belong to a version.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentVersionLinks {
    /// This version.
    pub document_version: Link,
    /// Its metadata.
    pub document_version_metadata: Link,
    /// Its content.
    pub document_version_download: Link,
    /// All versions of the document.
    pub document_versions: Link,
    /// Page about the document, for a browser.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document_details: Option<Link>,
}

/// An address.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Link {
    /// The complete address.
    pub url: Url,
}

impl From<Url> for Link {
    fn from(url: Url) -> Self {
        Self { url }
    }
}

/// Name and size of a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileDescription {
    /// Name with extension.
    pub name: String,
    /// Size in bytes.
    #[serde(deserialize_with = "crate::serde_helpers::size")]
    pub size_in_bytes: u64,
}

/// Further information about a version.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentMetadata {
    /// The entries.
    pub metadata: Vec<MetadataEntry>,
}

/// One piece of information.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MetadataEntry {
    /// Name of the property.
    pub name: String,
    /// One or more values, written as text.
    pub value: Vec<String>,
    /// How to understand the values.
    pub data_type: MetadataType,
}

open_enum! {
    /// Type of the values in a [`MetadataEntry`].
    MetadataType {
        /// Any text.
        String = "string",
        /// `true` or `false`.
        Boolean = "boolean",
        /// Date and time.
        DateTime = "date-time",
        /// Date.
        Date = "date",
        /// Whole number of 32 bits.
        Integer32 = "integer32",
        /// Whole number of 64 bits.
        Integer64 = "integer64",
        /// Number with a fraction.
        Number = "number",
        /// Address.
        Url = "url",
    }
}

/// Request of `POST /upload-documents`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UploadDocuments {
    /// Where to return.
    pub callback: CallbackLink,
    /// Value from an earlier exchange, so that the user continues in the same place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_context: Option<String>,
    /// Files the application wants to upload.
    pub files: Vec<FileToUpload>,
}

impl Validate for UploadDocuments {
    fn validate(&self) -> Result<(), ValidationError> {
        let mut check = Check::default();
        self.callback.check(&mut check);
        for (index, file) in self.files.iter().enumerate() {
            check.not_empty(&file.file_name, format!("files[{index}].file_name"));
            if let Some(id) = &file.document_id {
                check.not_empty(id, format!("files[{index}].document_id"));
            }
        }
        check_session_ids(
            &mut check,
            self.files.iter().map(|file| &file.session_file_id),
        );
        check.finish()
    }
}

/// The IDs connect the steps of an upload, so every file needs its own.
fn check_session_ids<'a>(check: &mut Check, ids: impl Iterator<Item = &'a String>) {
    let mut seen = HashSet::new();
    for (index, id) in ids.enumerate() {
        let path = format!("files[{index}].session_file_id");
        check.not_empty(id, path.clone());
        check.that(seen.insert(id), path, "must be different for every file");
    }
    check.that(!seen.is_empty(), "files", "must contain at least one file");
}

/// A file the application wants to upload. Its size is not known yet.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileToUpload {
    /// Name to show to the user.
    pub file_name: String,
    /// Identifier chosen by the application. Valid only during this upload.
    pub session_file_id: String,
    /// The document that gets a new version. Without it, the file is a new document.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub document_id: Option<String>,
}

/// Answer to [`UploadDocuments`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentUploadSession {
    /// Page to open in a browser. It should be random, valid once and only for a short time.
    pub upload_ui_url: Url,
    /// How long the page is valid, in seconds.
    pub expires_in: u32,
    /// Largest file the server accepts. Required by the schema.
    #[serde(deserialize_with = "crate::serde_helpers::size")]
    pub max_size_in_bytes: u64,
}

/// Sizes of the files, sent when the user has described them.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UploadFileDetails {
    /// One entry for each file.
    pub files: Vec<UploadFileDetail>,
}

impl Validate for UploadFileDetails {
    fn validate(&self) -> Result<(), ValidationError> {
        let mut check = Check::default();
        check_session_ids(
            &mut check,
            self.files.iter().map(|file| &file.session_file_id),
        );
        check.finish()
    }
}

/// Size of one file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UploadFileDetail {
    /// Size in bytes.
    #[serde(deserialize_with = "crate::serde_helpers::size")]
    pub size_in_bytes: u64,
    /// The identifier from [`FileToUpload`].
    pub session_file_id: String,
}

/// Instructions for uploading the files.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentsToUpload {
    /// Value for later requests, so that the user continues in the same place.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub server_context: Option<String>,
    /// One entry for each file.
    pub documents_to_upload: Vec<DocumentToUpload>,
}

/// Instructions for uploading one file.
///
/// The application sends every part, in any order, and then calls `upload_completion` with an empty
/// body. It does not tell the server what storage answered to the parts, such as an `ETag`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentToUpload {
    /// The identifier from [`FileToUpload`].
    pub session_file_id: String,
    /// The requests to make.
    pub upload_file_parts: Vec<UploadFilePart>,
    /// Address to call when all parts are uploaded.
    pub upload_completion: Link,
    /// Address to call to stop the upload.
    pub upload_cancellation: Link,
}

impl DocumentToUpload {
    /// Checks that the parts contain every byte of a file of this size exactly once.
    #[must_use]
    pub fn covers(&self, size: NonZeroU64) -> bool {
        let mut ranges: Vec<_> = self
            .upload_file_parts
            .iter()
            .map(|part| (part.content_range_start, part.content_range_end))
            .collect();
        ranges.sort_unstable();
        let mut next = Some(0);
        for (start, end) in ranges {
            if next != Some(start) || end < start {
                return false;
            }
            next = end.checked_add(1);
        }
        next == Some(size.get())
    }
}

/// How to send one part of a file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UploadFilePart {
    /// Address, often of a storage service instead of the server itself.
    pub url: Url,
    /// Method of the request.
    pub http_method: UploadMethod,
    /// Headers the request must have.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub additional_headers: Option<Headers>,
    /// Whether to send the access token. Usually not, because storage is a different service.
    #[serde(default, deserialize_with = "crate::serde_helpers::flag")]
    pub include_authorization: bool,
    /// Bytes to send before and after the part.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub multipart_form_data: Option<MultipartFormData>,
    /// First byte of the part. The first byte of the file is 0.
    #[serde(deserialize_with = "crate::serde_helpers::size")]
    pub content_range_start: u64,
    /// Last byte of the part. This byte belongs to the part.
    #[serde(deserialize_with = "crate::serde_helpers::size")]
    pub content_range_end: u64,
}

/// Method for uploading a part.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum UploadMethod {
    /// `PUT`, used by S3 and similar storage.
    Put,
    /// `POST`.
    Post,
}

/// Headers of a request.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Headers {
    /// The headers.
    pub values: Vec<Header>,
}

/// One header.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Header {
    /// Name.
    pub name: String,
    /// Value.
    pub value: String,
}

/// Bytes around a part of the file. They count towards `Content-Length`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MultipartFormData {
    /// Bytes before the part.
    pub prefix: Base64,
    /// Bytes after the part.
    pub suffix: Base64,
}

/// Divides a file into parts of `part_size` bytes. The last one may be smaller.
///
/// An empty file cannot be described by the Documents API, because the last byte of a part is always
/// included. This is why the size cannot be zero.
///
/// ```
/// use std::num::NonZeroU64;
/// let size = |bytes| NonZeroU64::new(bytes).unwrap();
/// let parts: Vec<_> = opencde::documents::parts(size(25), size(10)).collect();
/// assert_eq!(parts, [0..=9, 10..=19, 20..=24]);
/// ```
pub fn parts(size: NonZeroU64, part_size: NonZeroU64) -> impl Iterator<Item = RangeInclusive<u64>> {
    let last = size.get() - 1;
    let mut next = Some(0);
    std::iter::from_fn(move || {
        let start = next.filter(|start| *start <= last)?;
        let end = start.saturating_add(part_size.get() - 1).min(last);
        next = end.checked_add(1);
        Some(start..=end)
    })
}

/// Request of `POST /document-versions`: which documents to look up.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentQuery {
    /// Identifiers from [`DocumentVersion::document_id`].
    pub document_ids: Vec<String>,
}

/// Answer to [`DocumentQuery`].
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct DocumentQueryResult {
    /// The latest version of each document, in any order.
    pub versions: Vec<DocumentVersion>,
}

/// Makes the `reference` of a BCF file that points to a document version.
///
/// Returns `None` if the address does not use `https`, which the specification requires.
///
/// ```
/// use opencde::documents::{bcf_reference, document_version_url};
/// let url = "https://cde.example/documents/1/versions/3".parse().unwrap();
/// let reference = bcf_reference(&url).unwrap();
/// assert_eq!(reference, "open-cde-documents://cde.example/documents/1/versions/3");
/// assert_eq!(document_version_url(&reference), Some(url));
/// ```
#[must_use]
pub fn bcf_reference(document_version: &Url) -> Option<String> {
    let address = document_version.as_str().strip_prefix("https://")?;
    is_browser_target(document_version).then(|| format!("{BCF_SCHEME}{address}"))
}

/// Reads the address of a document version from the `reference` of a BCF file.
#[must_use]
pub fn document_version_url(reference: &str) -> Option<Url> {
    let address = reference.strip_prefix(BCF_SCHEME)?;
    // Some servers may put the complete address after the scheme.
    let address = address.strip_prefix("https://").unwrap_or(address);
    Url::parse(&format!("https://{address}"))
        .ok()
        .filter(is_browser_target)
}
