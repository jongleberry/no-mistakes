use super::{Options, RULE_ID};
use crate::config::v2::schema::RuleDef;
use anyhow::Result;

pub(super) const CORRELATED_EXISTS_SET_OP: &str = "correlated-exists-set-operation";
pub(super) const NOT_IN_SUBQUERY: &str = "not-in-subquery";
pub(super) const COUNT_FOR_EXISTENCE: &str = "count-for-existence";
pub(super) const CONSTANT_MATERIALIZED_CTE: &str = "constant-materialized-cte";
pub(super) const COUNT_BOOLEAN_EXPRESSION: &str = "count-boolean-expression";
pub(super) const LITERAL_LIMIT: &str = "literal-limit";
pub(super) const KEYSET_ONLY_SWEEP: &str = "keyset-only-sweep";
pub(super) const UPDATED_AT_SWEEP: &str = "updated-at-sweep";
pub(super) const DISJOINT_TARGET_OR: &str = "disjoint-target-or";
pub(super) const VACUOUS_NOT_NULL_OR: &str = "vacuous-not-null-or";
pub(super) const UPSERT_OVERWRITES_ALL: &str = "upsert-overwrites-all";
pub(super) const UNION_ARM_PER_ITEM: &str = "union-arm-per-item";
pub(super) const LOOKUP_INSERT_BEFORE_READ: &str = "lookup-insert-before-read";
pub(super) const BANNED_FUNCTION_CALL: &str = "banned-function-call";
pub(super) const NOOP_UPSERT: &str = "noop-upsert";
pub(super) const SELF_ASSIGNMENT_UPDATE: &str = "self-assignment-update";

#[derive(Clone, Copy, Default)]
pub(crate) struct BannedShapes {
    pub(super) correlated_exists_set_operation: bool,
    pub(super) not_in_subquery: bool,
    pub(super) count_for_existence: bool,
    pub(super) constant_materialized_cte: bool,
    pub(super) count_boolean_expression: bool,
    pub(super) literal_limit: bool,
    pub(super) keyset_only_sweep: bool,
    pub(super) updated_at_sweep: bool,
    pub(super) banned_function_call: bool,
    pub(super) noop_upsert: bool,
    pub(super) self_assignment_update: bool,
    pub(super) disjoint_target_or: bool,
    pub(super) vacuous_not_null_or: bool,
    pub(super) upsert_overwrites_all: bool,
    pub(super) union_arm_per_item: bool,
    pub(super) lookup_insert_before_read: bool,
}

pub(crate) fn requires_schema_catalog(rule: &RuleDef) -> Result<bool> {
    let options: Options = rule.try_rule_options()?;
    Ok(banned_shapes(&options.banned_shapes)?.uses_configured_catalog())
}

impl BannedShapes {
    pub(super) fn uses_configured_catalog(&self) -> bool {
        self.requires_schema_catalog() || self.count_boolean_expression
    }

    pub(super) fn requires_schema_catalog(&self) -> bool {
        self.updated_at_sweep
            || self.disjoint_target_or
            || self.vacuous_not_null_or
            || self.upsert_overwrites_all
    }

    pub(super) fn unanalyzable_target(&self) -> &'static str {
        if self.correlated_exists_set_operation {
            CORRELATED_EXISTS_SET_OP
        } else if self.not_in_subquery {
            NOT_IN_SUBQUERY
        } else if self.count_for_existence {
            COUNT_FOR_EXISTENCE
        } else if self.constant_materialized_cte {
            CONSTANT_MATERIALIZED_CTE
        } else if self.count_boolean_expression {
            COUNT_BOOLEAN_EXPRESSION
        } else if self.literal_limit {
            LITERAL_LIMIT
        } else if self.keyset_only_sweep {
            KEYSET_ONLY_SWEEP
        } else if self.updated_at_sweep {
            UPDATED_AT_SWEEP
        } else if self.noop_upsert {
            NOOP_UPSERT
        } else if self.self_assignment_update {
            SELF_ASSIGNMENT_UPDATE
        } else if self.disjoint_target_or {
            DISJOINT_TARGET_OR
        } else if self.vacuous_not_null_or {
            VACUOUS_NOT_NULL_OR
        } else if self.upsert_overwrites_all {
            UPSERT_OVERWRITES_ALL
        } else if self.union_arm_per_item {
            UNION_ARM_PER_ITEM
        } else if self.lookup_insert_before_read {
            LOOKUP_INSERT_BEFORE_READ
        } else {
            BANNED_FUNCTION_CALL
        }
    }
}

pub(super) fn banned_shapes(values: &[String]) -> Result<BannedShapes> {
    let mut shapes = BannedShapes::default();
    let values = if values.is_empty() {
        vec![CORRELATED_EXISTS_SET_OP.to_string()]
    } else {
        values.to_vec()
    };
    for shape in &values {
        if shape.eq_ignore_ascii_case(CORRELATED_EXISTS_SET_OP) {
            shapes.correlated_exists_set_operation = true;
        } else if shape.eq_ignore_ascii_case(NOT_IN_SUBQUERY) {
            shapes.not_in_subquery = true;
        } else if shape.eq_ignore_ascii_case(COUNT_FOR_EXISTENCE) {
            shapes.count_for_existence = true;
        } else if shape.eq_ignore_ascii_case(CONSTANT_MATERIALIZED_CTE) {
            shapes.constant_materialized_cte = true;
        } else if shape.eq_ignore_ascii_case(COUNT_BOOLEAN_EXPRESSION) {
            shapes.count_boolean_expression = true;
        } else if shape.eq_ignore_ascii_case(LITERAL_LIMIT) {
            shapes.literal_limit = true;
        } else if shape.eq_ignore_ascii_case(KEYSET_ONLY_SWEEP) {
            shapes.keyset_only_sweep = true;
        } else if shape.eq_ignore_ascii_case(UPDATED_AT_SWEEP) {
            shapes.updated_at_sweep = true;
        } else if shape.eq_ignore_ascii_case(BANNED_FUNCTION_CALL) {
            shapes.banned_function_call = true;
        } else if shape.eq_ignore_ascii_case(NOOP_UPSERT) {
            shapes.noop_upsert = true;
        } else if shape.eq_ignore_ascii_case(SELF_ASSIGNMENT_UPDATE) {
            shapes.self_assignment_update = true;
        } else if shape.eq_ignore_ascii_case(DISJOINT_TARGET_OR) {
            shapes.disjoint_target_or = true;
        } else if shape.eq_ignore_ascii_case(VACUOUS_NOT_NULL_OR) {
            shapes.vacuous_not_null_or = true;
        } else if shape.eq_ignore_ascii_case(UPSERT_OVERWRITES_ALL) {
            shapes.upsert_overwrites_all = true;
        } else if shape.eq_ignore_ascii_case(UNION_ARM_PER_ITEM) {
            shapes.union_arm_per_item = true;
        } else if shape.eq_ignore_ascii_case(LOOKUP_INSERT_BEFORE_READ) {
            shapes.lookup_insert_before_read = true;
        } else {
            anyhow::bail!("{RULE_ID}: unknown bannedShapes value `{shape}`");
        }
    }
    Ok(shapes)
}
