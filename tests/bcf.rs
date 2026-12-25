//! Rules of BCF API that the schemas do not contain.

use opencde::{
    Validate,
    bcf::*,
    foundation::{AuthenticationInfo, ClientRegistration, RegisteredClient, Versions},
};
use serde::de::DeserializeOwned;
use serde_json::{Value, json};

/// Paths of the broken rules.
fn problems<T: DeserializeOwned + Validate>(value: Value) -> Vec<String> {
    let value: T = serde_json::from_value(value).unwrap();
    match value.validate() {
        Ok(()) => Vec::new(),
        Err(error) => error
            .violations
            .into_iter()
            .map(|violation| violation.path)
            .collect(),
    }
}

const NONE: [&str; 0] = [];

fn camera() -> Value {
    json!({
        "camera_view_point": { "x": 1.0, "y": 2.0, "z": 3.0 },
        "camera_direction": { "x": 0.0, "y": 1.0, "z": 0.0 },
        "camera_up_vector": { "x": 0.0, "y": 0.0, "z": 1.0 },
        "field_of_view": 60.0,
        "view_to_world_scale": 10.0,
        "aspect_ratio": 1.5,
    })
}

fn png() -> Value {
    json!({ "snapshot_type": "png", "snapshot_data": "iVBORw0KGgo=" })
}

#[test]
fn a_viewpoint_needs_a_camera_or_a_picture() {
    let check = problems::<ViewpointCreate>;
    assert_eq!(check(json!({ "perspective_camera": camera() })), NONE);
    assert_eq!(check(json!({ "orthogonal_camera": camera() })), NONE);
    assert_eq!(check(json!({ "snapshot": png() })), NONE);
    assert_eq!(
        check(json!({ "snapshot": png(), "perspective_camera": camera() })),
        NONE
    );
    assert_eq!(check(json!({})), ["snapshot"]);
    assert_eq!(
        check(json!({ "perspective_camera": camera(), "orthogonal_camera": camera() })),
        ["perspective_camera"]
    );
}

#[test]
fn details_of_a_viewpoint_need_a_camera() {
    let plane = json!([{
        "location": { "x": 0.0, "y": 0.0, "z": 0.0 },
        "direction": { "x": 0.0, "y": 0.0, "z": 1.0 },
    }]);
    let line = json!([{
        "start_point": { "x": 0.0, "y": 0.0, "z": 0.0 },
        "end_point": { "x": 0.0, "y": 0.0, "z": 1.0 },
    }]);
    let components = json!({ "visibility": { "default_visibility": true } });
    for (name, value) in [
        ("clipping_planes", plane),
        ("lines", line),
        ("components", components),
    ] {
        let without = json!({ "snapshot": png(), name: value.clone() });
        assert_eq!(
            problems::<ViewpointCreate>(without),
            ["perspective_camera"],
            "{name}"
        );
        let with = json!({ "perspective_camera": camera(), name: value });
        assert_eq!(problems::<ViewpointCreate>(with), NONE, "{name}");
    }
    // An empty list says nothing.
    let empty = json!({ "snapshot": png(), "lines": [] });
    assert_eq!(problems::<ViewpointCreate>(empty), NONE);
}

#[test]
fn numbers_of_a_camera_must_make_sense() {
    let zero = json!({ "x": 0.0, "y": 0.0, "z": 0.0 });
    for (field, value) in [
        ("camera_direction", zero.clone()),
        ("camera_up_vector", zero),
        ("aspect_ratio", json!(0.0)),
        ("field_of_view", json!(180.0)),
        ("field_of_view", json!(0.0)),
    ] {
        let mut camera = camera();
        camera[field] = value;
        let path = format!("perspective_camera.{field}");
        assert_eq!(
            problems::<ViewpointCreate>(json!({ "perspective_camera": camera })),
            [path]
        );
    }
    let mut camera = camera();
    camera["view_to_world_scale"] = json!(-1.0);
    assert_eq!(
        problems::<ViewpointCreate>(json!({ "orthogonal_camera": camera })),
        ["orthogonal_camera.view_to_world_scale"]
    );
}

#[test]
fn a_picture_must_have_the_stated_format() {
    // This is SVG, which a browser would run.
    let svg = json!({ "snapshot_type": "png", "snapshot_data": "PHN2Zz48L3N2Zz4=" });
    assert_eq!(
        problems::<ViewpointCreate>(json!({ "snapshot": svg })),
        ["snapshot.snapshot_data"]
    );
    let mut wrong = png();
    wrong["snapshot_type"] = json!("jpg");
    assert_eq!(
        problems::<ViewpointCreate>(json!({ "snapshot": wrong })),
        ["snapshot.snapshot_data"]
    );
    wrong["snapshot_type"] = json!("svg");
    assert!(serde_json::from_value::<SnapshotCreate>(wrong).is_err());
}

#[test]
fn elements_need_an_identifier_and_a_valid_color() {
    let components = json!({
        "selection": [{ "ifc_guid": "2O2Fr$t4X7Zf8NOew3FNr2" }, { "authoring_tool_id": "7" }, {}],
        "coloring": [
            { "color": "40E0D0", "components": [{ "ifc_guid": "a" }] },
            { "color": "ff40e0d0", "components": [] },
            { "color": "red", "components": [{}] },
            { "color": "40E0DG", "components": null },
        ],
        "visibility": { "exceptions": [{}] },
    });
    assert_eq!(
        problems::<ViewpointCreate>(
            json!({ "perspective_camera": camera(), "components": components })
        ),
        [
            "components.selection[2]",
            "components.visibility.exceptions[0]",
            "components.coloring[2].color",
            "components.coloring[2].components[0]",
            "components.coloring[3].color",
        ]
    );
    assert_eq!(
        problems::<ViewpointCreate>(json!({ "perspective_camera": camera(), "components": {} })),
        ["components.visibility"]
    );
}

#[test]
fn a_document_reference_has_one_target() {
    let check = problems::<DocumentReferenceCreate>;
    assert_eq!(check(json!({ "url": "https://a.example/" })), NONE);
    assert_eq!(check(json!({ "document_guid": "1", "url": null })), NONE);
    assert_eq!(
        check(json!({ "document_guid": "1", "url": "https://a.example/" })),
        ["url"]
    );
    assert_eq!(check(json!({ "description": "nothing" })), ["url"]);
}

#[test]
fn texts_must_not_be_empty() {
    assert_eq!(problems::<TopicCreate>(json!({ "title": " " })), ["title"]);
    assert_eq!(problems::<TopicUpdate>(json!({ "title": "Clash" })), NONE);
    assert_eq!(problems::<ProjectUpdate>(json!({ "name": "" })), ["name"]);
    assert_eq!(
        problems::<CommentCreate>(json!({ "comment": "" })),
        ["comment"]
    );
    assert_eq!(
        problems::<CommentUpdate>(json!({ "comment": "", "viewpoint_guid": "1" })),
        NONE
    );
}

#[test]
fn unknown_actions_are_kept() {
    let actions = json!(["update", "teleport"]);
    let read: Vec<TopicAction> = serde_json::from_value(actions.clone()).unwrap();
    assert_eq!(
        read,
        [TopicAction::Update, TopicAction::Other("teleport".into())]
    );
    assert_eq!(serde_json::to_value(read).unwrap(), actions);
}

#[test]
fn a_missing_list_is_not_an_empty_list() {
    // Section 1.10 of the Foundation API: no list can mean that there are no restrictions.
    let read = |json| {
        serde_json::from_value::<TopicAuthorization>(json)
            .unwrap()
            .topic_actions
    };
    assert_eq!(read(json!({})), None);
    assert_eq!(read(json!({ "topic_actions": null })), None);
    assert_eq!(read(json!({ "topic_actions": [] })), Some(vec![]));
}

#[test]
fn names_from_the_examples_are_understood() {
    let file: File = serde_json::from_value(json!({ "file_name": "a.ifc" })).unwrap();
    assert_eq!(
        serde_json::to_value(&file).unwrap(),
        json!({ "filename": "a.ifc" })
    );
    let event: TopicEvent = serde_json::from_value(json!({
        "topic_guid": "1", "date": "2024-05-31T12:30:00Z", "author": "a@example.com",
        "events": [{ "type": "label_added", "value": "Heating" }],
    }))
    .unwrap();
    assert_eq!(event.actions[0].kind, TopicEventType::LabelAdded);
}

#[test]
fn foundation_rules() {
    assert_eq!(
        problems::<AuthenticationInfo>(json!({ "http_basic_supported": true })),
        NONE
    );
    assert_eq!(
        problems::<AuthenticationInfo>(json!({ "oauth2_auth_url": "https://a.example/" })),
        ["oauth2_token_url"]
    );
    let client = |redirect| json!({ "client_name": "App", "redirect_url": redirect });
    assert_eq!(
        problems::<ClientRegistration>(client("http://localhost:8080")),
        NONE
    );
    assert_eq!(
        problems::<ClientRegistration>(client("javascript:alert(1)")),
        ["redirect_url"]
    );

    let versions: Versions = serde_json::from_value(json!({ "versions": [
        { "api_id": "bcf", "version_id": "2.1" },
        { "api_id": "bcf", "version_id": "3.0", "api_base_url": "https://a.example/bcf" },
    ]}))
    .unwrap();
    let bcf = versions.find("bcf", "3.0").unwrap();
    assert_eq!(bcf.api_base_url.as_deref(), Some("https://a.example/bcf"));
    assert_eq!(versions.find("documents", "1.0"), None);
}

#[test]
fn a_secret_is_not_in_debug_output() {
    let client = RegisteredClient {
        client_id: "app".into(),
        client_secret: "hunter2".into(),
    };
    let debug = format!("{client:?}");
    assert!(
        debug.contains("app") && !debug.contains("hunter2"),
        "{debug}"
    );
}
