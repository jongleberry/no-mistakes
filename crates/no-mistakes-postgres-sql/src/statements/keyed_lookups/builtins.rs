pub(super) const SAFE_PURE_FUNCTIONS: &[&str] = &[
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

pub(super) fn catalog_scalar_name(name: &str) -> bool {
    static NAMES: std::sync::LazyLock<crate::fx::FxHashSet<&str>> =
        std::sync::LazyLock::new(|| {
            include_str!("catalog-scalar-names.txt")
                .split_ascii_whitespace()
                .collect()
        });
    NAMES.contains(name)
}

pub(super) fn catalog_set_returning_name(name: &str) -> bool {
    static NAMES: std::sync::LazyLock<crate::fx::FxHashSet<&str>> =
        std::sync::LazyLock::new(|| {
            include_str!("catalog-set-returning-names.txt")
                .split_ascii_whitespace()
                .collect()
        });
    NAMES.contains(name)
}
