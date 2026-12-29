use super::{
    bounds, dedupe, fallback, insert, lines, mutations, not_exists, select, sweeps, tokens::Tokens,
    trigger, value, wrappers, writes, SqlColumnUseFact, SqlConflictArbiter, SqlFactSite,
    SqlInsertFact, SqlRelationPredicateFact, SqlSelectFact, SqlStarProjectionFact,
    SqlStatementFileFacts, SqlTriggerFact, SqlVariantLocations,
};
mod collect;
mod dynamic_execute;
mod grouping;
pub(super) mod indirect;
mod inserts;
mod lifecycle;
pub(super) mod locations;
mod parse;
mod policy;
mod projection;
mod query_shapes;
mod sources;
use crate::{parse::PreparedSql, statement_facts::SqlLocationDemand};
use collect::{collect_one, FactOut};
pub use lifecycle::project_bounds;
use lifecycle::LifecycleBuilder;
pub use parse::extract_sql_statement_facts;
pub use parse::{
    extract_from_parsed_with_recovered_placeholders, extract_sql_conflict_policy_facts,
    extract_sql_lock_scope_facts, extract_sql_statement_facts_with_bounds,
    extract_sql_statement_facts_with_json_writes, extract_sql_statement_facts_with_location_demand,
    extract_sql_statement_facts_with_policy,
    extract_sql_statement_facts_with_recovered_placeholders, extract_sql_variant_statement_facts,
    extract_with_bound_values,
};
use policy::table_keyword;
pub use sources::StatementPolicySources;
use sources::StatementSources;
use sqlparser::ast::{Spanned, Statement};
use std::{collections::HashMap, sync::Arc};
mod prepared;
use prepared::PreparedStatements;
mod extract;
use extract::extract_from_parsed_and_sources;

pub use super::not_exists::has_top_level_not_exists_in;
