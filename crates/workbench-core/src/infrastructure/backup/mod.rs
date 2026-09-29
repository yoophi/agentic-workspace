//! Fixture-only foundation; no production backup/restore adapters are wired.
pub mod fixture_payloads;
pub mod schema_verifier;

mod ledger_schema;

mod ledger_results;

mod settings_policy;

mod fixture_deserialization;

mod declared_env;
pub use declared_env::BoundDeclaredEnvFixtureReport;

mod admission_policy;
pub use admission_policy::{
    BoundAdmissionFixtureReport, FixtureAdmissionRequirement, FixturePolicyDecision,
    FixtureRequirementKind, LifecycleFixtureDisposition, ProductionPrerequisite,
};
