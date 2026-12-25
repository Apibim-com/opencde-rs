//! Compares the types with the official schemas and examples.
//!
//! Run `scripts/fetch-specs.sh` first, then `cargo test --test conformance -- --ignored`.
//!
//! For each schema, a value with every property is generated, read into the Rust type and written
//! again. If a property is missing or has another name or type, the result differs.

use std::{fs, path::Path};

use opencde::{
    bcf::{self, CommentEventType, TopicAction, TopicEventType},
    documents, foundation,
};
use serde::{Serialize, de::DeserializeOwned};
use serde_json::{Map, Value, json};

fn read(path: &str) -> String {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("specs")
        .join(path);
    fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{}: {error}. Run scripts/fetch-specs.sh", path.display()))
}

/// What to put into a generated value.
#[derive(Clone, Copy, PartialEq)]
enum Fill {
    Everything,
    RequiredOnly,
    /// Everything that is required, and `null` for the rest where the schema allows it.
    Null,
}

/// Generates values from a schema.
struct Generator<'a> {
    /// Finds the schema for a `$ref`, and the place to resolve further references from.
    resolve: &'a dyn Fn(&str, &str) -> (String, Value),
}

impl Generator<'_> {
    fn value(&self, base: &str, name: &str, schema: &Value, fill: Fill) -> Value {
        if let Some(reference) = schema["$ref"].as_str() {
            let (base, schema) = (self.resolve)(base, reference);
            return self.value(&base, name, &schema, fill);
        }
        if let Some(parts) = schema["allOf"].as_array() {
            let mut all = Map::new();
            for part in parts {
                let Value::Object(object) = self.value(base, name, part, fill) else {
                    panic!("{name}: allOf of something else than objects");
                };
                all.extend(object);
            }
            return Value::Object(all);
        }
        if let Some(values) = schema["enum"].as_array() {
            return values[0].clone();
        }
        let kind = match &schema["type"] {
            Value::Array(kinds) => kinds.iter().find(|kind| *kind != "null").unwrap(),
            kind => kind,
        };
        match kind.as_str().unwrap_or("object") {
            "object" => self.object(base, schema, fill),
            "array" => {
                let items = &schema["items"];
                match items["enum"].as_array() {
                    Some(values) => json!(values),
                    None => json!([self.value(base, name, items, fill)]),
                }
            }
            "integer" => json!(7),
            "number" => json!(1.5),
            "boolean" => json!(true),
            "string" => json!(text(name, schema)),
            other => panic!("{name}: unknown type {other}"),
        }
    }

    fn object(&self, base: &str, schema: &Value, fill: Fill) -> Value {
        let empty = Map::new();
        let properties = schema["properties"].as_object().unwrap_or(&empty);
        let mut object = Map::new();
        for (name, property) in properties {
            // Two styles: a flag in the property, and a list in the object.
            let required = property["required"] == json!(true)
                || schema["required"]
                    .as_array()
                    .is_some_and(|names| names.contains(&json!(name)));
            if required || fill == Fill::Everything {
                object.insert(name.clone(), self.value(base, name, property, fill));
            } else if fill == Fill::Null && is_nullable(property) {
                object.insert(name.clone(), Value::Null);
            }
        }
        Value::Object(object)
    }
}

fn is_nullable(schema: &Value) -> bool {
    schema["nullable"] == json!(true)
        || schema["type"]
            .as_array()
            .is_some_and(|kinds| kinds.contains(&json!("null")))
}

fn text(name: &str, schema: &Value) -> &'static str {
    match schema["format"].as_str() {
        Some("base64" | "byte") => "AAEC",
        Some("date-time") => "2024-05-31T12:30:00Z",
        // The BCF schemas do not mark times.
        _ if name == "date" || name.ends_with("_date") => "2024-05-31T12:30:00Z",
        // The Documents schemas do not mark addresses.
        _ if name == "url" || name.ends_with("_url") => "https://cde.example/some/path?x=1",
        _ => "text",
    }
}

fn check<T: DeserializeOwned + Serialize>(generator: &Generator<'_>, base: &str, schema: &Value) {
    let everything = generator.value(base, "", schema, Fill::Everything);
    let value: T = serde_json::from_value(everything.clone())
        .unwrap_or_else(|error| panic!("{base}: {error}\n{everything:#}"));
    assert_eq!(serde_json::to_value(&value).unwrap(), everything, "{base}");

    for fill in [Fill::RequiredOnly, Fill::Null] {
        let sparse = generator.value(base, "", schema, fill);
        serde_json::from_value::<T>(sparse.clone())
            .unwrap_or_else(|error| panic!("{base}: {error}\n{sparse:#}"));
    }
}

fn json_file(directory: &str, path: &str) -> Value {
    let path = format!("{directory}/{path}");
    serde_json::from_str(&read(&path)).unwrap_or_else(|error| panic!("{path}: {error}"))
}

/// Joins a file and a relative reference from it.
fn relative(base: &str, reference: &str) -> String {
    let mut parts: Vec<_> = base.split('/').collect();
    parts.pop();
    for part in reference.split('/') {
        match part {
            ".." => drop(parts.pop()),
            "." => {}
            part => parts.push(part),
        }
    }
    parts.join("/")
}

fn check_files(directory: &str, checks: &[(&str, Check)], without_type: &[&str]) {
    let resolve = |base: &str, reference: &str| {
        let path = relative(base, reference);
        let schema = json_file(directory, &path);
        (path, schema)
    };
    let generator = Generator { resolve: &resolve };
    for (path, check) in checks {
        check(&generator, path, &json_file(directory, path));
    }

    // Nobody forgets a schema.
    let root = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("specs")
        .join(directory);
    let mut found = Vec::new();
    list_files(&root, &root, &mut found);
    for path in found {
        let known = checks.iter().any(|(known, _)| *known == path);
        assert!(
            known || without_type.contains(&&*path),
            "no check for {path}"
        );
    }
}

fn list_files(root: &Path, directory: &Path, found: &mut Vec<String>) {
    for entry in fs::read_dir(directory).unwrap() {
        let path = entry.unwrap().path();
        if path.is_dir() {
            list_files(root, &path, found);
        } else {
            let path = path.strip_prefix(root).unwrap();
            found.push(path.to_str().unwrap().replace('\\', "/"));
        }
    }
}

type Check = fn(&Generator<'_>, &str, &Value);

#[test]
#[ignore = "needs scripts/fetch-specs.sh"]
fn foundation_schemas() {
    check_files(
        "foundation-API/schemas",
        &[
            ("versions_GET.json", check::<foundation::Versions>),
            ("auth_GET.json", check::<foundation::AuthenticationInfo>),
            (
                "dynRegClient_POST.json",
                check::<foundation::ClientRegistration>,
            ),
            (
                "dynRegClient_GET.json",
                check::<foundation::RegisteredClient>,
            ),
            ("user_GET.json", check::<foundation::User>),
            ("error.json", check::<foundation::ErrorBody>),
        ],
        &[],
    );
}

#[test]
#[ignore = "needs scripts/fetch-specs.sh"]
fn bcf_schemas() {
    check_files(
        "BCF-API/Schemas",
        &[
            ("Project/project_GET.json", check::<bcf::Project>),
            ("Project/project_PUT.json", check::<bcf::ProjectUpdate>),
            ("Project/extensions_GET.json", check::<bcf::Extensions>),
            ("User/user_GET.json", check::<foundation::User>),
            ("error.json", check::<foundation::ErrorBody>),
            ("Collaboration/Topic/topic_GET.json", check::<bcf::Topic>),
            (
                "Collaboration/Topic/topic_POST.json",
                check::<bcf::TopicCreate>,
            ),
            (
                "Collaboration/Topic/topic_PUT.json",
                check::<bcf::TopicUpdate>,
            ),
            (
                "Collaboration/Topic/bim_snippet.json",
                check::<bcf::BimSnippet>,
            ),
            (
                "Collaboration/RelatedTopic/related_topic_GET.json",
                check::<bcf::RelatedTopic>,
            ),
            (
                "Collaboration/RelatedTopic/related_topic_PUT.json",
                check::<bcf::RelatedTopic>,
            ),
            ("Collaboration/File/file_GET.json", check::<bcf::File>),
            ("Collaboration/File/file_PUT.json", check::<bcf::File>),
            (
                "Collaboration/File/project_file_information.json",
                check::<bcf::ProjectFile>,
            ),
            (
                "Collaboration/File/project_files_information_GET.json",
                check::<Vec<bcf::ProjectFile>>,
            ),
            (
                "Collaboration/File/project_file_display_information.json",
                check::<bcf::DisplayField>,
            ),
            (
                "Collaboration/Comment/comment_GET.json",
                check::<bcf::Comment>,
            ),
            (
                "Collaboration/Comment/comment_POST.json",
                check::<bcf::CommentCreate>,
            ),
            (
                "Collaboration/Comment/comment_PUT.json",
                check::<bcf::CommentUpdate>,
            ),
            (
                "Collaboration/Document/document_GET.json",
                check::<bcf::Document>,
            ),
            (
                "Collaboration/DocumentReference/document_reference_GET.json",
                check::<bcf::DocumentReference>,
            ),
            (
                "Collaboration/DocumentReference/document_reference_POST.json",
                check::<bcf::DocumentReferenceCreate>,
            ),
            (
                "Collaboration/DocumentReference/document_reference_PUT.json",
                check::<bcf::DocumentReferenceUpdate>,
            ),
            (
                "Collaboration/Events/topic_event_GET.json",
                check::<bcf::TopicEvent>,
            ),
            (
                "Collaboration/Events/comment_event_GET.json",
                check::<bcf::CommentEvent>,
            ),
            (
                "Collaboration/Events/event_action.json",
                check::<bcf::EventAction<TopicEventType>>,
            ),
            (
                "Collaboration/Viewpoint/viewpoint_GET.json",
                check::<bcf::Viewpoint>,
            ),
            (
                "Collaboration/Viewpoint/viewpoint_POST.json",
                check::<bcf::ViewpointCreate>,
            ),
            (
                "Collaboration/Viewpoint/selection_GET.json",
                check::<bcf::Selection>,
            ),
            (
                "Collaboration/Viewpoint/coloring_GET.json",
                check::<bcf::ColoringList>,
            ),
            (
                "Collaboration/Action/comment_actions.json",
                check::<Vec<bcf::CommentAction>>,
            ),
            (
                "Collaboration/Action/project_actions.json",
                check::<Vec<bcf::ProjectAction>>,
            ),
            (
                "Collaboration/Action/topic_actions.json",
                check::<Vec<TopicAction>>,
            ),
            (
                "Collaboration/Action/viewpoint_actions.json",
                check::<Vec<bcf::ViewpointAction>>,
            ),
        ],
        // Parts of the schemas above.
        &[
            "Collaboration/Viewpoint/bitmap_GET.json",
            "Collaboration/Viewpoint/bitmap_POST.json",
            "Collaboration/Viewpoint/clipping_plane.json",
            "Collaboration/Viewpoint/coloring.json",
            "Collaboration/Viewpoint/component.json",
            "Collaboration/Viewpoint/component_list.json",
            "Collaboration/Viewpoint/components.json",
            "Collaboration/Viewpoint/direction.json",
            "Collaboration/Viewpoint/line.json",
            "Collaboration/Viewpoint/location.json",
            "Collaboration/Viewpoint/orthogonal_camera.json",
            "Collaboration/Viewpoint/perspective_camera.json",
            "Collaboration/Viewpoint/point.json",
            "Collaboration/Viewpoint/snapshot_GET.json",
            "Collaboration/Viewpoint/snapshot_POST.json",
            "Collaboration/Viewpoint/view_setup_hints.json",
            "Collaboration/Viewpoint/visibility.json",
            "Collaboration/Viewpoint/visibility_GET.json",
        ],
    );
}

#[test]
#[ignore = "needs scripts/fetch-specs.sh"]
fn documents_schemas() {
    let specification: Value =
        serde_yaml_ng::from_str(&read("documents-API/swagger.yaml")).unwrap();
    let schemas = specification["components"]["schemas"].as_object().unwrap();
    let resolve = |_: &str, reference: &str| {
        let name = reference.strip_prefix("#/components/schemas/").unwrap();
        (name.to_owned(), schemas[name].clone())
    };
    let generator = Generator { resolve: &resolve };
    let checks: &[(&str, Check)] = &[
        ("SelectDocuments", check::<documents::SelectDocuments>),
        (
            "DocumentDiscoverySessionInitialization",
            check::<documents::DocumentDiscoverySession>,
        ),
        ("SelectedDocuments", check::<documents::SelectedDocuments>),
        ("DocumentVersion", check::<documents::DocumentVersion>),
        ("DocumentVersions", check::<documents::DocumentVersions>),
        (
            "DocumentVersionLinks",
            check::<documents::DocumentVersionLinks>,
        ),
        ("DocumentMetadata", check::<documents::DocumentMetadata>),
        ("DocumentMetadataEntry", check::<documents::MetadataEntry>),
        ("UploadDocuments", check::<documents::UploadDocuments>),
        (
            "DocumentUploadSessionInitialization",
            check::<documents::DocumentUploadSession>,
        ),
        ("UploadFileDetails", check::<documents::UploadFileDetails>),
        ("UploadFileDetail", check::<documents::UploadFileDetail>),
        ("DocumentsToUpload", check::<documents::DocumentsToUpload>),
        ("DocumentToUpload", check::<documents::DocumentToUpload>),
        (
            "UploadFilePartInstruction",
            check::<documents::UploadFilePart>,
        ),
        ("MultipartFormData", check::<documents::MultipartFormData>),
        ("Headers", check::<documents::Headers>),
        ("HeaderValue", check::<documents::Header>),
        ("FileToUpload", check::<documents::FileToUpload>),
        ("FileDescription", check::<documents::FileDescription>),
        ("CallbackLink", check::<documents::CallbackLink>),
        ("LinkData", check::<documents::Link>),
        ("DocumentQuery", check::<documents::DocumentQuery>),
        (
            "DocumentQueryResult",
            check::<documents::DocumentQueryResult>,
        ),
    ];
    for (name, check) in checks {
        check(&generator, name, &schemas[*name]);
    }
    for name in schemas.keys() {
        assert!(
            checks.iter().any(|(known, _)| known == name),
            "no check for {name}"
        );
    }
}

/// Enums keep unknown texts, so the tests above would not notice a missing variant.
#[test]
#[ignore = "needs scripts/fetch-specs.sh"]
fn every_listed_value_is_known() {
    fn known<T: DeserializeOwned + std::fmt::Debug>(values: &Value) {
        let values = values.as_array().unwrap();
        assert!(!values.is_empty());
        for value in values {
            let read = format!("{:?}", serde_json::from_value::<T>(value.clone()).unwrap());
            assert!(!read.starts_with("Other"), "{value} is unknown");
        }
    }
    let actions = |name| {
        let path = format!("Collaboration/Action/{name}_actions.json");
        json_file("BCF-API/Schemas", &path)["items"]["enum"].clone()
    };
    known::<bcf::ProjectAction>(&actions("project"));
    known::<TopicAction>(&actions("topic"));
    known::<bcf::CommentAction>(&actions("comment"));
    known::<bcf::ViewpointAction>(&actions("viewpoint"));

    let documents: Value = serde_yaml_ng::from_str(&read("documents-API/swagger.yaml")).unwrap();
    let entry = &documents["components"]["schemas"]["DocumentMetadataEntry"];
    known::<documents::MetadataType>(&entry["properties"]["data_type"]["enum"]);
    let part = &documents["components"]["schemas"]["UploadFilePartInstruction"]["allOf"][1];
    known::<documents::UploadMethod>(&part["properties"]["http_method"]["enum"]);

    // Event types are only in the tables of the text.
    let text = read("BCF-API/README.md");
    let table = |title: &str| {
        let rows = text.split(title).nth(1).unwrap().lines().skip(4);
        let names = rows
            .take_while(|line| line.starts_with('|'))
            .map(|line| json!(line.split('|').nth(1).unwrap()));
        Value::Array(names.collect())
    };
    known::<TopicEventType>(&table("**Topic event types**"));
    known::<CommentEventType>(&table("**Comment event types**"));
    known::<foundation::OAuth2Flow>(&foundation_flows(&read("foundation-API/README.md")));
}

fn foundation_flows(text: &str) -> Value {
    let names = text
        .lines()
        .filter_map(|line| line.strip_prefix("* `")?.split_once("` - [4."))
        .map(|(name, _)| json!(name));
    Value::Array(names.collect())
}

/// Fields that the text allows in a query.
#[test]
#[ignore = "needs scripts/fetch-specs.sh"]
fn query_fields_match_the_text() {
    use opencde::query::{Field, FieldKind};

    fn compare<F: Field>(section: &str) {
        let rows = |title: &str| -> Vec<(String, String)> {
            let table = section.split(title).nth(1).unwrap().lines().skip(4);
            table
                .take_while(|line| line.starts_with('|'))
                .map(|line| {
                    let mut cells = line.split('|').skip(1).map(|cell| cell.trim().to_owned());
                    (cells.next().unwrap(), cells.next().unwrap())
                })
                .collect()
        };
        let kind = |field: &F| match field.filter_kind()? {
            FieldKind::Text => Some("string"),
            FieldKind::DateTime => Some("datetime"),
            FieldKind::TextList => Some("array (string)"),
        };
        let mut ours: Vec<_> = F::ALL
            .iter()
            .filter_map(|field| Some((field.name().to_owned(), kind(field)?.to_owned())))
            .collect();
        let mut theirs = rows("**Odata filter parameters**");
        ours.sort();
        theirs.sort();
        assert_eq!(ours, theirs);

        let sortable = F::ALL.iter().filter(|field| field.is_sortable());
        let mut ours: Vec<_> = sortable.map(|field| field.name().to_owned()).collect();
        let theirs = rows("**Odata sort parameters**");
        let mut theirs: Vec<_> = theirs.into_iter().map(|(name, _)| name).collect();
        ours.sort();
        theirs.sort();
        assert_eq!(ours, theirs);
    }

    let text = read("BCF-API/README.md");
    let section = |title: &str| {
        text.split(title)
            .nth(1)
            .unwrap()
            .split("\n### ")
            .next()
            .unwrap()
    };
    compare::<bcf::TopicField>(section("\n### 3.2.1 "));
    compare::<bcf::CommentField>(section("\n### 3.4.1 "));
    compare::<bcf::TopicEventField>(section("\n### 3.9.1 "));
    compare::<bcf::CommentEventField>(section("\n### 3.10.1 "));
}

/// Finds JSON in a Markdown file: indented after `Body:`, or in a `json` block.
fn examples(text: &str) -> Vec<(String, Value)> {
    let mut found = Vec::new();
    let mut heading = "";
    let mut lines = text.lines().peekable();
    while let Some(line) = lines.next() {
        if line.starts_with('#') {
            heading = line;
        }
        let block = line == "```json";
        if !block && line.trim() != "Body:" {
            continue;
        }
        let mut json = String::new();
        while let Some(line) = lines.next_if(|line| {
            if block {
                *line != "```"
            } else {
                line.is_empty() || line.starts_with("    ")
            }
        }) {
            // Some blocks start with the request line.
            if json.is_empty() && !line.trim_start().starts_with(['{', '[']) {
                continue;
            }
            json.push_str(line);
            json.push('\n');
        }
        if let Ok(value) = serde_json::from_str(&json) {
            found.push((heading.to_owned(), value));
        }
    }
    found
}

#[test]
#[ignore = "needs scripts/fetch-specs.sh"]
fn documents_examples() {
    fn reads<T: DeserializeOwned>(value: &Value) {
        serde_json::from_value::<T>(value.clone()).unwrap_or_else(|e| panic!("{e}\n{value:#}"));
    }
    let checks: &[fn(&Value)] = &[
        reads::<bcf::ProjectFile>,
        reads::<documents::SelectDocuments>,
        reads::<documents::DocumentDiscoverySession>,
        reads::<documents::SelectedDocuments>,
        reads::<documents::UploadDocuments>,
        reads::<documents::DocumentUploadSession>,
        reads::<documents::UploadFileDetails>,
        reads::<documents::DocumentsToUpload>,
        reads::<documents::UploadFilePart>,
        reads::<documents::DocumentVersion>,
        reads::<documents::DocumentQueryResult>,
    ];
    let examples = examples(&read("documents-API/README.md"));
    // The example of `DocumentQuery` is in a block without a language.
    assert_eq!(examples.len(), checks.len(), "{examples:#?}");
    for ((_, value), check) in examples.iter().zip(checks) {
        check(value);
    }
}

#[test]
#[ignore = "needs scripts/fetch-specs.sh"]
fn bcf_examples() {
    fn reads<T: DeserializeOwned>(value: &Value) -> Result<(), String> {
        serde_json::from_value::<T>(value.clone())
            .map(drop)
            .map_err(|error| error.to_string())
    }
    type Reads = fn(&Value) -> Result<(), String>;
    // Which types an example in a section may have: requests and responses.
    let sections: &[(&str, &[Reads])] = &[
        ("3.1.1 ", &[reads::<Vec<bcf::Project>>]),
        ("3.1.2 ", &[reads::<bcf::Project>]),
        (
            "3.1.3 ",
            &[reads::<bcf::Project>, reads::<bcf::ProjectUpdate>],
        ),
        ("3.1.4 ", &[reads::<bcf::Extensions>]),
        ("3.2.1 ", &[reads::<Vec<bcf::Topic>>]),
        ("3.2.2 ", &[reads::<bcf::Topic>, reads::<bcf::TopicCreate>]),
        ("3.2.3 ", &[reads::<bcf::Topic>]),
        ("3.2.4 ", &[reads::<bcf::Topic>, reads::<bcf::TopicUpdate>]),
        ("3.3.1 ", &[reads::<Vec<bcf::ProjectFile>>]),
        ("3.3.2 ", &[reads::<Vec<bcf::File>>]),
        ("3.3.3 ", &[reads::<Vec<bcf::File>>]),
        ("3.4.1 ", &[reads::<Vec<bcf::Comment>>]),
        (
            "3.4.2 ",
            &[reads::<bcf::Comment>, reads::<bcf::CommentCreate>],
        ),
        ("3.4.3 ", &[reads::<bcf::Comment>]),
        (
            "3.4.4 ",
            &[reads::<bcf::Comment>, reads::<bcf::CommentUpdate>],
        ),
        ("3.5.1 ", &[reads::<Vec<bcf::Viewpoint>>]),
        (
            "3.5.2.13 ",
            &[reads::<bcf::Viewpoint>, reads::<bcf::ViewpointCreate>],
        ),
        ("3.5.3 ", &[reads::<bcf::Viewpoint>]),
        ("3.5.6 ", &[reads::<bcf::Selection>]),
        ("3.5.7 ", &[reads::<bcf::ColoringList>]),
        ("3.5.8 ", &[reads::<bcf::VisibilityInfo>]),
        ("3.6.1 ", &[reads::<Vec<bcf::RelatedTopic>>]),
        ("3.6.2 ", &[reads::<Vec<bcf::RelatedTopic>>]),
        ("3.7.1 ", &[reads::<Vec<bcf::DocumentReference>>]),
        (
            "3.7.2 ",
            &[
                reads::<bcf::DocumentReference>,
                reads::<bcf::DocumentReferenceCreate>,
            ],
        ),
        (
            "3.7.3 ",
            &[
                reads::<bcf::DocumentReference>,
                reads::<bcf::DocumentReferenceUpdate>,
            ],
        ),
        ("3.8.1 ", &[reads::<Vec<bcf::Document>>]),
        ("3.8.2 ", &[reads::<bcf::Document>]),
        ("3.9.1 ", &[reads::<Vec<bcf::TopicEvent>>]),
        ("3.9.2 ", &[reads::<Vec<bcf::TopicEvent>>]),
        ("3.10.1 ", &[reads::<Vec<bcf::CommentEvent>>]),
        ("3.10.2 ", &[reads::<Vec<bcf::CommentEvent>>]),
    ];
    let mut read_examples = 0;
    let mut problems = Vec::new();
    for (heading, value) in examples(&read("BCF-API/README.md")) {
        let heading = heading.trim_start_matches(['#', ' ']);
        // Section 1 explains authorization with fragments.
        if heading.starts_with("1.") {
            continue;
        }
        let section = sections
            .iter()
            .find(|(prefix, _)| heading.starts_with(prefix));
        let Some((_, types)) = section else {
            problems.push(format!("no type for {heading}"));
            continue;
        };
        let errors: Vec<_> = types
            .iter()
            .filter_map(|reads| reads(&value).err())
            .collect();
        if errors.len() == types.len() {
            problems.push(format!("{heading}: {errors:?}"));
        }
        read_examples += 1;
    }
    assert!(problems.is_empty(), "{problems:#?}");
    assert!(read_examples >= 40, "only {read_examples} examples found");
}
