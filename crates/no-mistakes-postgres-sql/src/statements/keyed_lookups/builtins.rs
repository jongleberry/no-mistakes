/// Built-in functions that give one result for one input. Computed upsert values accept them too,
/// with a few more that only that rule needs.
pub(in crate::statements) const SAFE_PURE_FUNCTIONS: &[&str] = &[
    "coalesce",
    "nullif",
    "lower",
    "upper",
    "btrim",
    "ltrim",
    "rtrim",
    "trim",
    "substr",
    "substring",
    "left",
    "right",
    "length",
    "char_length",
    "character_length",
    "octet_length",
    "replace",
    "split_part",
    "abs",
    "ceil",
    "ceiling",
    "floor",
    "round",
    "trunc",
    "greatest",
    "least",
    "date_trunc",
    "extract",
    "date_part",
    "md5",
    "sha256",
    "encode",
    "decode",
    "jsonb_extract_path",
    "jsonb_extract_path_text",
    "json_extract_path",
    "json_extract_path_text",
];

pub(super) const ONE_ARGUMENT_AGGREGATES: &[&str] = &[
    "any_value",
    "array_agg",
    "avg",
    "bit_and",
    "bit_or",
    "bit_xor",
    "bool_and",
    "bool_or",
    "count",
    "every",
    "json_agg",
    "json_agg_strict",
    "jsonb_agg",
    "jsonb_agg_strict",
    "max",
    "min",
    "range_agg",
    "range_intersect_agg",
    "stddev",
    "stddev_pop",
    "stddev_samp",
    "sum",
    "var_pop",
    "var_samp",
    "variance",
    "xmlagg",
];

pub(super) const TWO_ARGUMENT_AGGREGATES: &[&str] = &[
    "corr",
    "covar_pop",
    "covar_samp",
    "json_object_agg",
    "json_object_agg_strict",
    "json_object_agg_unique",
    "json_object_agg_unique_strict",
    "jsonb_object_agg",
    "jsonb_object_agg_strict",
    "jsonb_object_agg_unique",
    "jsonb_object_agg_unique_strict",
    "regr_avgx",
    "regr_avgy",
    "regr_count",
    "regr_intercept",
    "regr_r2",
    "regr_slope",
    "regr_sxx",
    "regr_sxy",
    "regr_syy",
    "string_agg",
];

// The ordinary-function inventory includes SRFs. A '+' marks names absent from
// PostgreSQL 12's pg_proc.dat (proname with default prokind = 'f'). Only an
// explicit pg_catalog qualifier proves their identity on older servers.
pub(crate) fn catalog_scalar_name(name: &str) -> bool {
    catalog_function_known(name, true)
}

pub(in crate::statements) fn catalog_function_known(name: &str, qualified: bool) -> bool {
    static NAMES: std::sync::LazyLock<crate::fx::FxHashMap<&str, bool>> =
        std::sync::LazyLock::new(|| {
            include_str!("catalog-scalar-names.txt")
                .split_ascii_whitespace()
                .map(|entry| (entry.trim_start_matches('+'), entry.starts_with('+')))
                .collect()
        });
    NAMES.get(name).is_some_and(|later| qualified || !later)
}

pub(super) fn catalog_set_returning_name(name: &str) -> bool {
    crate::statements::SET_RETURNING_BUILTINS
        .binary_search(&name)
        .is_ok()
}
