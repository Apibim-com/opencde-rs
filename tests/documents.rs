//! The download and upload flows, seen from both sides.
//!
//! The scenarios follow the server and client of <https://github.com/Dangl-IT/Dangl.OpenCDE>.

use std::num::NonZeroU64;

use opencde::{Base64, Validate, documents::*};
use proptest::prelude::*;
use serde_json::json;
use url::Url;

fn url(text: &str) -> Url {
    text.parse().unwrap()
}

fn callback(text: &str) -> CallbackLink {
    CallbackLink {
        url: url(text),
        expires_in: 3600,
    }
}

fn problems(value: &impl Validate) -> Vec<String> {
    match value.validate() {
        Ok(()) => Vec::new(),
        Err(error) => error
            .violations
            .into_iter()
            .map(|violation| violation.path)
            .collect(),
    }
}

#[test]
fn the_application_finds_the_chosen_documents_in_the_callback() {
    let result = url("https://cde.example/instructions?session=1&x=a b");
    // The application's own parameters stay.
    let callback = callback("http://localhost:8080/done?state=abc");
    let address = callback.with_selected_documents(&result);
    assert_eq!(
        address.as_str(),
        "http://localhost:8080/done?state=abc&selected_documents_url=\
         https%3A%2F%2Fcde.example%2Finstructions%3Fsession%3D1%26x%3Da%2520b"
    );
    assert_eq!(selected_documents_url(&address), Some(result.clone()));
    assert_eq!(upload_documents_url(&address), None);

    let address = callback.with_upload_documents(&result);
    assert_eq!(upload_documents_url(&address), Some(result));
}

#[test]
fn the_application_refuses_strange_addresses_in_the_callback() {
    for value in [
        "",
        "x",
        "javascript:alert(1)",
        "file:///etc/passwd",
        "https://me:pw@cde.example/",
    ] {
        let mut address = url("http://localhost/done");
        address
            .query_pairs_mut()
            .append_pair("selected_documents_url", value);
        assert_eq!(selected_documents_url(&address), None, "{value}");
    }
    assert_eq!(selected_documents_url(&url("http://localhost/done")), None);
}

#[test]
fn only_the_own_computer_is_loopback() {
    for address in [
        "http://localhost:8080/x",
        "http://127.0.0.1/",
        "http://127.9.9.9/",
        "http://[::1]:1/",
        "http://LOCALHOST/",
    ] {
        assert!(callback(address).is_loopback(), "{address}");
    }
    for address in [
        "https://example.com/",
        "http://localhost.example.com/",
        "http://127.0.0.1.example.com/",
        "http://localhost@example.com/",
        "http://user@localhost/",
        "http://:password@localhost/",
        "http://0.0.0.0/",
        "http://192.168.0.1/",
        "ftp://localhost/",
    ] {
        assert!(!callback(address).is_loopback(), "{address}");
    }
}

#[test]
fn a_callback_must_be_a_web_address() {
    let request = |callback| SelectDocuments {
        callback,
        server_context: None,
        supported_file_extensions: Some(vec![".ifc".into(), "ifc".into(), ".".into()]),
    };
    assert_eq!(
        problems(&request(callback("https://app.example/"))),
        [
            "supported_file_extensions[1]",
            "supported_file_extensions[2]"
        ]
    );
    for address in [
        "javascript:alert(1)",
        "data:text/html,x",
        "http://user@app.example/",
    ] {
        assert_eq!(
            problems(&request(callback(address)))[0],
            "callback.url",
            "{address}"
        );
    }
}

#[test]
fn file_types_limit_the_choice() {
    let mut request: SelectDocuments = serde_json::from_value(json!({
        "callback": { "url": "http://localhost/", "expires_in": 1 },
        "supported_file_extensions": [".ifc", ".ifcZIP"],
    }))
    .unwrap();
    assert!(request.supports("House.IFC"));
    assert!(request.supports("house.ifczip"));
    assert!(!request.supports("house.pdf"));
    request.supported_file_extensions = None;
    assert!(request.supports("house.pdf"));
}

#[test]
fn an_upload_needs_files_with_different_ids() {
    let file = |name: &str, id: &str| FileToUpload {
        file_name: name.into(),
        session_file_id: id.into(),
        document_id: None,
    };
    let mut request = UploadDocuments {
        callback: callback("http://localhost/"),
        server_context: None,
        files: vec![],
    };
    assert_eq!(problems(&request), ["files"]);
    request.files = vec![file("a.ifc", "1"), file("a.ifc", "2")];
    assert_eq!(problems(&request), [""; 0]);
    request.files = vec![file("a.ifc", "1"), file(" ", "1"), file("b.ifc", "")];
    assert_eq!(
        problems(&request),
        [
            "files[1].file_name",
            "files[1].session_file_id",
            "files[2].session_file_id"
        ]
    );
    let sizes = |ids: &[&str]| UploadFileDetails {
        files: ids
            .iter()
            .map(|id| UploadFileDetail {
                size_in_bytes: 1,
                session_file_id: (*id).into(),
            })
            .collect(),
    };
    assert_eq!(problems(&sizes(&["1", "1"])), ["files[1].session_file_id"]);
    assert_eq!(problems(&sizes(&[])), ["files"]);
}

#[test]
fn a_size_may_be_a_text() {
    let read = |size: serde_json::Value| {
        let file = json!({ "size_in_bytes": size, "session_file_id": "1" });
        serde_json::from_value::<UploadFileDetail>(file).map(|file| file.size_in_bytes)
    };
    assert_eq!(read(json!(1_048_576)).unwrap(), 1_048_576);
    assert_eq!(read(json!("1048576")).unwrap(), 1_048_576);
    assert_eq!(read(json!(i64::MAX)).unwrap(), i64::MAX as u64);
    for wrong in [
        json!(-1),
        json!("-1"),
        json!("+1"),
        json!(""),
        json!(1.5),
        json!(u64::MAX),
        json!("9223372036854775808"),
        json!(null),
    ] {
        assert!(read(wrong.clone()).is_err(), "{wrong}");
    }
}

#[test]
fn unknown_fields_are_ignored() {
    // Section 1.8 of the Foundation API.
    let link: Link =
        serde_json::from_value(json!({ "url": "https://a.example/", "new": 1 })).unwrap();
    assert_eq!(link, url("https://a.example/").into());
}

#[test]
fn bytes_around_a_part_are_base64() {
    let data: MultipartFormData =
        serde_json::from_value(json!({ "prefix": "U1RBUlQ=", "suffix": "" })).unwrap();
    assert_eq!(data.prefix, Base64(b"START".to_vec()));
    assert!(serde_json::from_value::<Base64>(json!("not base64!")).is_err());
}

fn document(ranges: impl IntoIterator<Item = (u64, u64)>) -> DocumentToUpload {
    let link = Link::from(url("https://cde.example/"));
    DocumentToUpload {
        session_file_id: "1".into(),
        upload_file_parts: ranges
            .into_iter()
            .map(|(start, end)| UploadFilePart {
                url: link.url.clone(),
                http_method: UploadMethod::Put,
                additional_headers: None,
                include_authorization: false,
                multipart_form_data: None,
                content_range_start: start,
                content_range_end: end,
            })
            .collect(),
        upload_completion: link.clone(),
        upload_cancellation: link,
    }
}

#[test]
fn parts_must_contain_the_whole_file_once() {
    let ten = NonZeroU64::new(10).unwrap();
    assert!(document([(0, 9)]).covers(ten));
    assert!(document([(5, 9), (0, 4)]).covers(ten));
    for (problem, ranges) in [
        ("nothing", vec![]),
        ("too short", vec![(0, 8)]),
        ("too long", vec![(0, 10)]),
        ("a gap", vec![(0, 3), (5, 9)]),
        ("an overlap", vec![(0, 5), (5, 9)]),
        ("twice", vec![(0, 9), (0, 9)]),
        ("backwards", vec![(0, 9), (10, 9)]),
        ("not from the start", vec![(1, 9)]),
        ("the end of all numbers", vec![(0, u64::MAX)]),
    ] {
        assert!(!document(ranges).covers(ten), "{problem}");
    }
}

#[test]
fn very_large_files_do_not_overflow() {
    let size = NonZeroU64::MAX;
    let parts: Vec<_> = parts(size, NonZeroU64::new(1 << 63).unwrap()).collect();
    assert_eq!(parts, [0..=(1 << 63) - 1, 1 << 63..=u64::MAX - 1]);
}

proptest! {
    #[test]
    fn a_divided_file_is_complete(size in 1u64..100_000, part in 1u64..5_000) {
        let (size, part) = (NonZeroU64::new(size).unwrap(), NonZeroU64::new(part).unwrap());
        let ranges: Vec<_> = parts(size, part).map(|range| (*range.start(), *range.end())).collect();
        let count = ranges.len() as u64;
        prop_assert_eq!(count, size.get().div_ceil(part.get()));
        prop_assert!(ranges.iter().all(|(start, end)| end - start < part.get()));
        prop_assert!(document(ranges).covers(size));
    }
}

#[test]
fn a_bcf_file_can_point_to_a_document() {
    let reference = "open-cde-documents://cde.example/d/1";
    assert_eq!(
        document_version_url(reference),
        Some(url("https://cde.example/d/1"))
    );
    let complete = "open-cde-documents://https://cde.example/d/1";
    assert_eq!(
        document_version_url(complete),
        Some(url("https://cde.example/d/1"))
    );
    for other in [
        "https://cde.example/",
        "open-cde-documents://",
        "open-cde-documents://me@cde.example/",
    ] {
        assert_eq!(document_version_url(other), None, "{other}");
    }
    assert_eq!(bcf_reference(&url("http://cde.example/d/1")), None);
}
