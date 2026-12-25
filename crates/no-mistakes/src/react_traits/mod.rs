pub mod analyze;
pub mod pipeline;
pub mod report;
pub mod traits;

pub use pipeline::check::check_enabled;
pub use pipeline::check::run_check_with_facts;
#[doc(hidden)]
pub use pipeline::check::{
    prepare_check_from_loaded_config, run_check_with_prepared_facts,
    run_check_with_prepared_facts_for_aggregate, PreparedReactCheck, PreparedReactFindings,
};
pub use pipeline::{run_analyze, run_analyze_with_tsconfig};
pub use pipeline::{run_check, run_check_with_tsconfig};
pub use pipeline::{run_usages, run_usages_with_tsconfig, UsagesInclude};
pub use report::text::{
    print_results, print_results_md, print_usages, print_usages_md, print_violations,
    print_violations_md,
};
pub use report::types::{
    AggregatedFacts, Callsite, ComponentFacts, ReactSuppressionTarget, Reported, UsagesReport,
    Violation,
};
