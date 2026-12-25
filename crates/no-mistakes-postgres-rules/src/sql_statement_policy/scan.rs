use super::{clauses::clause_finding, CompiledOptions, RULE_ID};
use no_mistakes_postgres_engine::{
    rule_options::{unparsed_sql, unrecoverable_sql},
    statements::SqlFactSite,
    SqlSchemaFileFacts, SqlSettingUse, SqlStatementFileFacts,
};
use no_mistakes_postgres_sql::migration::TRANSACTION_CONTROL_KINDS;
use no_mistakes_rule_kernel::finding::RuleFinding;

pub fn schema_findings(
    rel: &str,
    file: &SqlSchemaFileFacts,
    opts: &CompiledOptions,
) -> Vec<RuleFinding> {
    let mut findings = settings(rel, &file.setting_uses, opts);
    if opts.single_statement_transactions {
        findings.extend(file.single_statement_transactions.iter().map(|&line| {
            RuleFinding {
                rule: RULE_ID.into(),
                file: rel.into(),
                line,
                message: "This transaction wraps one already-atomic statement. Run it on its own to avoid extra transaction commands unless it needs an explicit transaction.".into(),
                import: None,
                target: Some("single-statement-transaction".into()),
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
            }
        }));
    }
    findings.extend(
        file.clause_uses
            .iter()
            .filter_map(|clause| clause_finding(rel, clause, opts)),
    );
    findings.extend(
        file.statement_kinds
            .iter()
            .filter(|statement| opts.banned.contains(&statement.kind))
            .map(|statement| RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: RULE_ID.to_string(),
                file: rel.into(),
                line: statement.line.max(1),
                message: statement_message(rel, statement.line.max(1), &statement.kind, false),
                import: None,
                target: Some(statement.kind.clone()),
            }),
    );
    findings
}

pub fn statement_findings(
    rel: &str,
    file: &SqlStatementFileFacts,
    opts: &CompiledOptions,
) -> Vec<(SqlFactSite, RuleFinding)> {
    let mut findings = Vec::new();
    if file.parse_failed && opts.fail_unanalyzable {
        findings.extend(
            file.parse_failure_sites()
                .map(|(site, line)| (site, unparsed(rel, line))),
        );
    }
    for (index, setting) in file.setting_uses.iter().enumerate() {
        findings.extend(
            settings(rel, std::slice::from_ref(setting), opts)
                .into_iter()
                .map(|finding| (SqlFactSite::Setting(index), finding)),
        );
    }
    for (index, clause) in file.clause_uses.iter().enumerate() {
        if let Some(finding) = clause_finding(rel, clause, opts) {
            findings.push((SqlFactSite::Clause(index), finding));
        }
    }
    for (index, statement) in file.statement_kinds.iter().enumerate() {
        if opts.banned.contains(&statement.kind) {
            findings.push((
                SqlFactSite::StatementKind(index),
                RuleFinding {
                    causes: Vec::new(),
                    uncovered_lines: Vec::new(),
                    rule: RULE_ID.into(),
                    file: rel.into(),
                    line: statement.line.max(1),
                    message: statement_message(rel, statement.line.max(1), &statement.kind, true),
                    import: None,
                    target: Some(statement.kind.clone()),
                },
            ));
        }
    }
    findings
}

fn statement_message(file: &str, line: usize, kind: &str, embedded: bool) -> String {
    let subject = if embedded {
        "executed SQL"
    } else {
        "SQL files matching this rule"
    };
    if TRANSACTION_CONTROL_KINDS.contains(&kind) {
        format!("{file}:{line}: {subject} must not use {kind}; the migration runner already owns the transaction")
    } else {
        format!("{file}:{line}: {subject} must not use {kind}")
    }
}

/// A call whose SQL text is unknown.
pub fn unanalyzable(file: &str, line: usize) -> RuleFinding {
    unknown(
        file,
        line,
        unrecoverable_sql(&format!(
            "{file}:{line}: executed SQL is not statically recoverable for statement policy"
        )),
    )
}

/// Executed SQL whose text is known but does not parse.
fn unparsed(file: &str, line: usize) -> RuleFinding {
    unknown(
        file,
        line,
        unparsed_sql(&format!(
            "{file}:{line}: executed SQL could not be parsed for statement policy"
        )),
    )
}

fn unknown(file: &str, line: usize, message: String) -> RuleFinding {
    RuleFinding {
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
        rule: RULE_ID.into(),
        file: file.into(),
        line,
        message,
        import: None,
        target: Some("unanalyzable-sql".into()),
    }
}

fn settings(file: &str, uses: &[SqlSettingUse], opts: &CompiledOptions) -> Vec<RuleFinding> {
    uses.iter()
        .filter(|setting| opts.settings.contains(&setting.name))
        .map(|setting| RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: RULE_ID.into(),
            file: file.into(),
            line: setting.line.max(1),
            message: format!(
                "{file}:{}: SQL matching this rule must not change PostgreSQL setting `{}`",
                setting.line.max(1),
                setting.name
            ),
            import: None,
            target: Some(format!("setting:{}", setting.name)),
        })
        .collect()
}
