use super::*;

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct WriteOptions {
    include: Vec<String>,
}

pub(in super::super) fn write_patterns(config: &NoMistakesConfig) -> Result<Vec<String>> {
    let mut patterns = Vec::new();
    for rule in config.rule_applications("postgres-no-generated-column-writes") {
        let options: WriteOptions = rule.try_rule_options()?;
        patterns.extend(if options.include.is_empty() {
            vec!["**/*.sql".into()]
        } else {
            options.include
        });
    }
    Ok(patterns)
}

pub(in super::super) fn write_ratchet_scopes(
    root: &Path,
    config: &NoMistakesConfig,
) -> Result<Vec<crate::codebase::postgres_analysis::scans::NativeSqlRatchetScope>> {
    let mut scopes = Vec::new();
    for rule in config.rule_applications("postgres-no-generated-column-writes") {
        let options: WriteOptions = rule.try_rule_options()?;
        let include = if options.include.is_empty() {
            vec!["**/*.sql".into()]
        } else {
            options.include
        };
        scopes.extend(
            crate::codebase::postgres_analysis::scans::NativeSqlRatchetScope::new(
                "postgres-no-generated-column-writes",
                &include,
                root,
                config,
                rule,
            )?,
        );
    }
    Ok(scopes)
}
