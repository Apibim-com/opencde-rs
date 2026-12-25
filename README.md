# opencde

Rust types, validation and query parsing for the [buildingSMART openCDE APIs](https://github.com/buildingSMART/OpenCDE-API). With these APIs, BIM applications exchange documents and issues with a Common Data Environment (CDE).

| Specification | Module | Covers |
|---|---|---|
| [Foundation API 1.1](https://github.com/buildingSMART/foundation-API/tree/release_1_1) | `foundation` | Versions, authentication information, client registration, current user, errors |
| [Documents API 1.0](https://github.com/buildingSMART/documents-API/tree/release_1_0) | `documents` | Choosing, downloading and uploading documents |
| [BCF API 3.0](https://github.com/buildingSMART/BCF-API/tree/release_3_0) | `bcf` | Topics, comments, viewpoints, files, document references, events |

> **Status: early.** The types match the official schemas, but the crate has not been used with other openCDE software yet. The API may change before version 1.0.

- **Works with any HTTP library, on both sides.** The crate has no server, client or storage.
- **Safe with untrusted input.** `$filter` becomes a tree of known fields and plain values, with limits on length, depth and number of conditions.
- **Pure Rust.** No `unsafe` code in this crate and no C libraries. It also builds for WebAssembly.

## Example

```bash
cargo add opencde serde_json
```

```rust
use opencde::{Validate, bcf::{TopicCreate, TopicField}, query::Query};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // The body of a request.
    let topic: TopicCreate = serde_json::from_str(r#"{ "title": "Duct hits beam" }"#)?;
    topic.validate()?;

    // The query of a request.
    let query = Query::<TopicField>::parse("$filter=topic_status eq 'Open'&$orderby=creation_date desc")?;
    println!("{:?}", query.filter);
    Ok(())
}
```

[`examples/filter_to_sql.rs`](https://github.com/Apibim-com/opencde-rs/blob/main/examples/filter_to_sql.rs) turns a filter into SQL in which every value is a parameter.

## What the crate does not do

- It does not check who may do what.
- It does not issue or check OAuth 2.0 tokens.
- It does not decide whether a callback address belongs to a known application. `CallbackLink::is_loopback` tells you when you do not have to ask.
- It checks how a picture starts, not whether the whole file is valid.
- It does not read or write BCF files (`.bcfzip`).

## Differences between text and schemas

The specifications contradict themselves in a few places. The crate reads both forms and writes the one from the schema:

| Where | Schema | Examples in the text |
|---|---|---|
| BCF, file of a topic | `filename` | `file_name` |
| BCF, topic and comment events | `actions` | `events` |
| Documents, size of a file | number | number as text |
| BCF, time in `$filter` | | `+01:00` not encoded, so it arrives as a space |

## Tests

```bash
cargo test
```

The types are also compared with the official schemas and examples. They are downloaded at fixed commits, because their licenses do not allow including them here:

```bash
./scripts/fetch-specs.sh
cargo test --test conformance -- --ignored
```

The scenarios in `tests/documents.rs` follow the flows of [Dangl.OpenCDE](https://github.com/Dangl-IT/Dangl.OpenCDE), an open source server and client in C#. No code was copied.

## License

[Apache License 2.0](https://github.com/Apibim-com/opencde-rs/blob/main/LICENSE). Unless you state otherwise, any contribution you submit is under the same license, as section 5 of the license says.

This is an independent project by [Apibim](https://apibim.com). It is not certified or endorsed by buildingSMART.
