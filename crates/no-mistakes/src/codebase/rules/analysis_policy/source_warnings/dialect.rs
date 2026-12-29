use no_mistakes_rule_kernel::paths::without_dot_slash;

pub(super) fn warn_dialect(
    warnings: &mut Vec<String>,
    field: &str,
    include: &[String],
    exclude: &[String],
) {
    for (key, values) in [("include", include), ("exclude", exclude)] {
        for (index, raw) in values.iter().enumerate() {
            let path = without_dot_slash(raw);
            let advice = if path.starts_with('!') {
                "treats `!` literally. Use separate include and exclude patterns."
            } else if key == "exclude" && path.ends_with('/') {
                "does not exclude descendants. End the pattern with `/**` to exclude the subtree."
            } else {
                continue;
            };
            warnings.push(format!("{field}.{key}[{index}]: `{raw}` {advice}"));
        }
    }
}
