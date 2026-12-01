// SPDX-License-Identifier: GPL-3.0-or-later
// Copyright (C) 2026 Maxim Krutovercev (RD2W) <mkrutovercev@yandex.ru>

//! JSON Schema and deserialization tests for tool parameter types.
//!
//! MCP clients must see `additionalProperties: false` for every tool argument
//! object, and serde must reject the extra field. `NoParams` is exempt: it has
//! no fields to protect and clients send an empty object.

use super::*;

/// Asserts that a parameter type rejects unknown fields.
///
/// `$valid` is the minimal JSON that deserializes into `$ty`; the macro proves
/// that input is accepted, that the generated schema forbids unknown
/// properties, and that adding `"bogus": 1` makes deserialization fail.
macro_rules! assert_rejects_unknown_fields {
    ($ty:ty, $valid:expr) => {{
        let valid: serde_json::Value =
            serde_json::from_str($valid).expect("test input must be valid JSON");
        serde_json::from_value::<$ty>(valid.clone())
            .expect(concat!(stringify!($ty), " must accept its minimal JSON"));

        let schema = serde_json::to_value(schemars::schema_for!($ty))
            .expect("parameter schema must serialize");
        assert_eq!(
            schema.get("additionalProperties"),
            Some(&serde_json::Value::Bool(false)),
            concat!(
                stringify!($ty),
                " schema must set additionalProperties to false"
            ),
        );

        let mut with_unknown = valid;
        with_unknown
            .as_object_mut()
            .expect("test input must be a JSON object")
            .insert("bogus".into(), 1.into());
        assert!(
            serde_json::from_value::<$ty>(with_unknown).is_err(),
            concat!(stringify!($ty), " must reject unknown fields"),
        );
    }};
}

/// Returns the `description` of a property in a type's JSON Schema.
fn property_description<T: JsonSchema>(property: &str) -> String {
    let schema =
        serde_json::to_value(schemars::schema_for!(T)).expect("parameter schema must serialize");
    schema["properties"][property]["description"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

#[test]
fn descriptions_state_argument_contracts() {
    let directory_path = property_description::<ListDirectoryParams>("path");
    assert!(
        directory_path.contains("/PROJECT/...") && directory_path.contains("/sample-project/art"),
        "source-root path description must show the /PROJECT shape: {directory_path}",
    );

    assert!(
        property_description::<SearchCodeParams>("max_results").contains("1-1000"),
        "max_results description must state its bounds",
    );
    assert!(
        property_description::<GetHistoryParams>("max").contains("1-1000"),
        "max description must state its bounds",
    );
    assert!(
        property_description::<AdvancedSearchParams>("start").contains("non-negative"),
        "start description must state that it is non-negative",
    );

    for description in [
        property_description::<SearchDefinitionParams>("project"),
        property_description::<SearchReferencesParams>("project"),
        property_description::<SearchFilePathParams>("project"),
        property_description::<SearchHistoryParams>("project"),
        property_description::<AdvancedSearchParams>("project"),
    ] {
        assert!(
            description.contains("empty = all"),
            "optional project description must state the empty-means-all contract: {description}",
        );
    }
}

#[test]
fn unknown_fields_are_rejected() {
    assert_rejects_unknown_fields!(SearchCodeParams, r#"{"query":"x"}"#);
    assert_rejects_unknown_fields!(SearchDefinitionParams, r#"{"symbol":"x"}"#);
    assert_rejects_unknown_fields!(SearchReferencesParams, r#"{"symbol":"x"}"#);
    assert_rejects_unknown_fields!(SearchFilePathParams, r#"{"path":"x"}"#);
    assert_rejects_unknown_fields!(SearchHistoryParams, r#"{"hist":"x"}"#);
    assert_rejects_unknown_fields!(AdvancedSearchParams, r#"{"full":"x"}"#);
    assert_rejects_unknown_fields!(SuggestParams, r#"{"project":"p","field":"full","caret":0}"#);
    assert_rejects_unknown_fields!(GetFileContentParams, r#"{"project":"p","path":"/a"}"#);
    assert_rejects_unknown_fields!(GetFileDefinitionsParams, r#"{"path":"/a"}"#);
    assert_rejects_unknown_fields!(GetFileGenreParams, r#"{"path":"/a"}"#);
    assert_rejects_unknown_fields!(ListDirectoryParams, r#"{"path":"/a"}"#);
    assert_rejects_unknown_fields!(GetHistoryParams, r#"{"path":"/a"}"#);
    assert_rejects_unknown_fields!(GetAnnotationParams, r#"{"path":"/a"}"#);
    assert_rejects_unknown_fields!(GetGroupProjectsParams, r#"{"group":"g"}"#);
    assert_rejects_unknown_fields!(ListProjectFilesParams, r#"{"project":"p"}"#);
    assert_rejects_unknown_fields!(ListProjectReposParams, r#"{"project":"p"}"#);
    assert_rejects_unknown_fields!(GetProjectPropertyParams, r#"{"project":"p","name":"n"}"#);
    assert_rejects_unknown_fields!(
        GetRepoPropertyParams,
        r#"{"field":"type","repository":"/p/r"}"#
    );
}
