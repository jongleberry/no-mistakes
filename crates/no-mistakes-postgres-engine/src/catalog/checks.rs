//! PostgreSQL catalog projection, conflict reporting, and replay-uncertainty checks.

pub mod project;
pub mod report;
pub mod types;
pub mod uncertainty;

pub use project::{project, ProjectInput};
pub use report::{escape_controls, migration_gaps, Reports};
pub use types::{
    ConflictAllowance, ConflictSeverity, ConflictTreatment, Evidence, Projection, Scope,
};
pub use uncertainty::{
    exact_routines_covered, supplement_resolution, unresolved, unresolved_in, ReplayGap, Resolution,
};
