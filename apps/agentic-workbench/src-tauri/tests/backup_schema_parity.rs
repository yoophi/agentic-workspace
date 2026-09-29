//! Native schema parity fixtures only. No app launch, store recovery or writes.
use agentic_workbench_lib::domain::{
    appearance_preferences::AppearancePreferences, session_window_state::SessionWindowState,
    worktree_workspace_layout::WorkspaceLayoutSettings,
};
use workbench_core::{
    domain::backup::StoreId, infrastructure::backup::schema_verifier::inspect_json_fixture,
};
#[test]
fn backup_native_appearance_fixture_matches_original_parser_normalization() {
    for raw in [
        "{}",
        r#"{"fontSizeStep":0}"#,
        r#"{"fontSizeStep":-128}"#,
        r#"{"fontSizeStep":-2}"#,
        r#"{"fontSizeStep":2}"#,
        r#"{"fontSizeStep":12}"#,
        r#"{"fontSizeStep":127}"#,
        r#"{"fontSizeStep":128}"#,
        r#"{"fontSizeStep":1.5}"#,
        r#"{"fontSizeStep":"private"}"#,
        r#"{"fontSizeStep":null}"#,
        r#"{"fontSizeStep":1,"legacyUnused":true}"#,
    ] {
        let original = serde_json::from_str::<AppearancePreferences>(raw);
        let report = inspect_json_fixture(StoreId::Appearance, Some(raw.as_bytes()));
        assert_eq!(original.is_ok(), report.is_ok());
        if let (Ok(original), Ok(report)) = (original, report) {
            let before = raw.as_bytes().to_vec();
            let parsed: serde_json::Value = serde_json::from_str(raw).unwrap();
            let canonical = serde_json::to_value(original).unwrap();
            assert_eq!(
                report.native_reader_adjustments(),
                usize::from(parsed != canonical)
            );
            assert_eq!(raw.as_bytes(), before);
            assert_eq!(
                report.font_size_step(),
                Some(original.font_size_step.value())
            );
        }
    }
}
#[test]
fn backup_native_window_fixture_matches_original_flattened_bounds_shape() {
    for raw in [
        "[]",
        r#"[{"workingDirectory":"fixture","x":-1,"y":2,"width":800,"height":600}]"#,
        r#"[{"workingDirectory":"fixture","x":0,"y":0,"width":-1,"height":600}]"#,
        r#"[{"workingDirectory":"fixture","x":0,"y":0,"width":4294967296,"height":600}]"#,
        r#"[{"workingDirectory":"fixture","x":0,"width":800,"height":600}]"#,
        r#"[{"workingDirectory":"fixture","x":0,"y":0,"width":800,"height":600,"legacyUnused":true}]"#,
    ] {
        let original = serde_json::from_str::<Vec<SessionWindowState>>(raw);
        let report = inspect_json_fixture(StoreId::SessionWindows, Some(raw.as_bytes()));
        assert_eq!(original.is_ok(), report.is_ok());
        if let (Ok(original), Ok(report)) = (original, report) {
            assert_eq!(report.records(), original.len());
        }
    }
}
#[test]
fn backup_native_layout_fixture_matches_original_optional_width_map_shape() {
    for raw in [
        "[]",
        r#"[{"workingDirectory":"fixture"}]"#,
        r#"[{"workingDirectory":"fixture","outerPanelWidthPx":null,"panelWidthsPx":{}}]"#,
        r#"[{"workingDirectory":"fixture","outerPanelWidthPx":500,"panelWidthsPx":{"fixture-panel":300}}]"#,
        r#"[{"workingDirectory":"fixture","panelWidthsPx":{"fixture-panel":-1}}]"#,
        r#"[{"workingDirectory":"fixture","panelWidthsPx":null}]"#,
        r#"[{"workingDirectory":"fixture","panelWidthsPx":{},"legacyUnused":true}]"#,
    ] {
        let original = serde_json::from_str::<Vec<WorkspaceLayoutSettings>>(raw);
        let report = inspect_json_fixture(StoreId::WorkspaceLayouts, Some(raw.as_bytes()));
        assert_eq!(original.is_ok(), report.is_ok());
        if let (Ok(original), Ok(report)) = (original, report) {
            assert_eq!(report.records(), original.len());
        }
    }
}
