//! Original pure settings rules as immutable fixture evidence only. This does
//! not normalize archived bytes, query a live catalog, or authorize launches.
use crate::{
    application::agent_run_settings_service::{effective_profiles, normalize_settings},
    domain::agent_run_settings::{
        AgentRunSettings, APP_COMMAND_OVERRIDE_SETTINGS_KEY, BUILT_IN_AGENT_TYPES,
    },
};
use std::collections::HashSet;
#[derive(Debug, Default)]
pub struct SettingsFixtureAudit {
    raw_environment_entries: usize,
    selected_rows: usize,
    unselected_rows: usize,
    disabled_selected_profiles: usize,
    ambiguous_selected_profiles: usize,
    normalization_changed_rows: usize,
    normalization_rejected_rows: usize,
    seeded_builtin_profiles: usize,
    missing_selected_profiles: usize,
    duplicate_profile_ids: usize,
    blank_profile_ids: usize,
    unknown_agent_types: usize,
}
impl SettingsFixtureAudit {
    pub fn selected_rows(&self) -> usize {
        self.selected_rows
    }
    pub fn unselected_rows(&self) -> usize {
        self.unselected_rows
    }
    pub fn disabled_selected_profiles(&self) -> usize {
        self.disabled_selected_profiles
    }
    pub fn ambiguous_selected_profiles(&self) -> usize {
        self.ambiguous_selected_profiles
    }
    /// Every original map entry, even blank keys/empty values or disabled profiles.
    pub fn raw_environment_entries(&self) -> usize {
        self.raw_environment_entries
    }
    pub fn normalization_changed_rows(&self) -> usize {
        self.normalization_changed_rows
    }
    pub fn normalization_rejected_rows(&self) -> usize {
        self.normalization_rejected_rows
    }
    pub fn seeded_builtin_profiles(&self) -> usize {
        self.seeded_builtin_profiles
    }
    pub fn missing_selected_profiles(&self) -> usize {
        self.missing_selected_profiles
    }
    pub fn duplicate_profile_ids(&self) -> usize {
        self.duplicate_profile_ids
    }
    pub fn blank_profile_ids(&self) -> usize {
        self.blank_profile_ids
    }
    pub fn unknown_agent_types(&self) -> usize {
        self.unknown_agent_types
    }
}
pub(super) fn inspect(rows: &[AgentRunSettings]) -> SettingsFixtureAudit {
    let mut result = SettingsFixtureAudit::default();
    let app = rows
        .iter()
        .find(|r| r.working_directory == APP_COMMAND_OVERRIDE_SETTINGS_KEY);
    let defaults = crate::domain::agent_run_settings::AgentCommandOverrides::default();
    // Same exact persisted app-global key used by original get_settings. Local
    // profile data is retained, but must not pretend to be the launch selector.
    let global = effective_profiles(app.map(|r| &r.command_overrides).unwrap_or(&defaults));
    for row in rows {
        result.raw_environment_entries += row.command_overrides.global_env.len()
            + row
                .command_overrides
                .profiles
                .iter()
                .map(|p| p.env.len())
                .sum::<usize>();
        match normalize_settings(row.clone()) {
            Ok(normalized) if normalized != *row => result.normalization_changed_rows += 1,
            Err(_) => result.normalization_rejected_rows += 1,
            _ => {}
        }
        let mut ids = HashSet::new();
        for profile in &row.command_overrides.profiles {
            let id = profile.id.trim();
            if id.is_empty() {
                result.blank_profile_ids += 1;
            } else if !ids.insert(id) {
                result.duplicate_profile_ids += 1;
            }
            if !BUILT_IN_AGENT_TYPES.contains(&profile.agent_type.trim()) {
                result.unknown_agent_types += 1;
            }
        }
        result.seeded_builtin_profiles += BUILT_IN_AGENT_TYPES
            .iter()
            .filter(|id| !ids.contains(**id))
            .count();
        // Original panel filters app-global profiles by enabled before selecting.
        // Even a missing/disabled selection can reach legacy/catalog fallback:
        // these are unresolved choices, never proof of launch failure/success.
        if row.working_directory != APP_COMMAND_OVERRIDE_SETTINGS_KEY {
            let selected = row.agent_id.trim();
            if selected.is_empty() {
                result.unselected_rows += 1;
            } else {
                result.selected_rows += 1;
                let matching: Vec<_> = global.iter().filter(|p| p.id == selected).collect();
                if matching.is_empty() {
                    result.missing_selected_profiles += 1;
                }
                if !matching.is_empty() && matching.iter().all(|p| !p.enabled) {
                    result.disabled_selected_profiles += 1;
                }
                if matching.len() > 1 {
                    result.ambiguous_selected_profiles += 1;
                }
            }
        }
    }
    result
}
