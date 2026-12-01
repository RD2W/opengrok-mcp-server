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

/// Asserts that a source-root path property shows the `/PROJECT/...` shape.
fn assert_source_root_path_description<T: JsonSchema>(property: &str) {
    let description = property_description::<T>(property);
    assert!(
        description.contains("/PROJECT/...") && description.contains("/sample-project/art"),
        "{}: source-root path description must show the /PROJECT shape: {description}",
        std::any::type_name::<T>(),
    );
}

/// Asserts that a `max_results` property states its `1-1000` bounds.
fn assert_max_results_description<T: JsonSchema>() {
    assert!(
        property_description::<T>("max_results").contains("1-1000"),
        "{}: max_results description must state its bounds",
        std::any::type_name::<T>(),
    );
}

#[test]
fn descriptions_state_argument_contracts() {
    assert_source_root_path_description::<GetFileDefinitionsParams>("path");
    assert_source_root_path_description::<GetFileGenreParams>("path");
    assert_source_root_path_description::<ListDirectoryParams>("path");
    assert_source_root_path_description::<GetHistoryParams>("path");
    assert_source_root_path_description::<GetAnnotationParams>("path");
    assert_source_root_path_description::<GetRepoPropertyParams>("repository");

    assert_max_results_description::<SearchCodeParams>();
    assert_max_results_description::<SearchDefinitionParams>();
    assert_max_results_description::<SearchReferencesParams>();
    assert_max_results_description::<SearchFilePathParams>();
    assert_max_results_description::<SearchHistoryParams>();
    assert_max_results_description::<AdvancedSearchParams>();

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

/// Generates one `#[test]` per parameter struct so a single failure does not
/// hide the rest.
macro_rules! unknown_fields_test {
    ($name:ident, $ty:ty, $valid:expr) => {
        #[test]
        fn $name() {
            assert_rejects_unknown_fields!($ty, $valid);
        }
    };
}

unknown_fields_test!(
    search_code_params_reject_unknown_fields,
    SearchCodeParams,
    r#"{"query":"x"}"#
);
unknown_fields_test!(
    search_definition_params_reject_unknown_fields,
    SearchDefinitionParams,
    r#"{"symbol":"x"}"#
);
unknown_fields_test!(
    search_references_params_reject_unknown_fields,
    SearchReferencesParams,
    r#"{"symbol":"x"}"#
);
unknown_fields_test!(
    search_file_path_params_reject_unknown_fields,
    SearchFilePathParams,
    r#"{"path":"x"}"#
);
unknown_fields_test!(
    search_history_params_reject_unknown_fields,
    SearchHistoryParams,
    r#"{"hist":"x"}"#
);
unknown_fields_test!(
    advanced_search_params_reject_unknown_fields,
    AdvancedSearchParams,
    r#"{"full":"x"}"#
);
unknown_fields_test!(
    suggest_params_reject_unknown_fields,
    SuggestParams,
    r#"{"project":"p","field":"full","caret":0}"#
);
unknown_fields_test!(
    get_file_content_params_reject_unknown_fields,
    GetFileContentParams,
    r#"{"project":"p","path":"/a"}"#
);
unknown_fields_test!(
    get_file_definitions_params_reject_unknown_fields,
    GetFileDefinitionsParams,
    r#"{"path":"/a"}"#
);
unknown_fields_test!(
    get_file_genre_params_reject_unknown_fields,
    GetFileGenreParams,
    r#"{"path":"/a"}"#
);
unknown_fields_test!(
    list_directory_params_reject_unknown_fields,
    ListDirectoryParams,
    r#"{"path":"/a"}"#
);
unknown_fields_test!(
    get_history_params_reject_unknown_fields,
    GetHistoryParams,
    r#"{"path":"/a"}"#
);
unknown_fields_test!(
    get_annotation_params_reject_unknown_fields,
    GetAnnotationParams,
    r#"{"path":"/a"}"#
);
unknown_fields_test!(
    get_group_projects_params_reject_unknown_fields,
    GetGroupProjectsParams,
    r#"{"group":"g"}"#
);
unknown_fields_test!(
    list_project_files_params_reject_unknown_fields,
    ListProjectFilesParams,
    r#"{"project":"p"}"#
);
unknown_fields_test!(
    list_project_repos_params_reject_unknown_fields,
    ListProjectReposParams,
    r#"{"project":"p"}"#
);
unknown_fields_test!(
    get_project_property_params_reject_unknown_fields,
    GetProjectPropertyParams,
    r#"{"project":"p","name":"n"}"#
);
unknown_fields_test!(
    get_repo_property_params_reject_unknown_fields,
    GetRepoPropertyParams,
    r#"{"field":"type","repository":"/p/r"}"#
);

/// Proves the `deny_unknown_fields` contract one layer closer to the MCP
/// router: rmcp deserializes tool arguments through `Parameters<P>`, which is
/// `#[serde(transparent)]` over `P`.
#[test]
fn mcp_parameters_boundary_rejects_unknown_fields() {
    use rmcp::handler::server::wrapper::Parameters;

    let valid: Parameters<SearchCodeParams> = serde_json::from_str(r#"{"query":"x"}"#)
        .expect("Parameters<SearchCodeParams> must accept its minimal JSON");
    assert_eq!(valid.0.query, "x");

    let with_unknown =
        serde_json::from_str::<Parameters<SearchCodeParams>>(r#"{"query":"x","bogus":1}"#);
    assert!(
        with_unknown.is_err(),
        "Parameters<SearchCodeParams> must reject unknown fields",
    );
}
