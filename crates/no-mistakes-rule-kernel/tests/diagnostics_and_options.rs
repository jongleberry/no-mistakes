use no_mistakes_rule_kernel::file_diagnostics::{
    route_application, sorted, AnalysisDiagnostics, ClassifiedInputFindings, InputUncertainty,
    Unanalyzable,
};
use no_mistakes_rule_kernel::finding::{
    sort_by_file, sort_by_file_and_message, sort_findings, FindingCause, RuleFinding,
};
use no_mistakes_rule_kernel::rule_context::{PreparedRuleContext, SourcedRuleContext};
use no_mistakes_rule_kernel::rule_ids::{closest_rule_id, UNUSED_ALLOW_ENTRY};
use no_mistakes_rule_kernel::run::finalize_findings;
use no_mistakes_rule_kernel::source_access::{
    checked_source, invalid_utf8, read_failure, read_language_source, read_source,
    unanalyzable_source, RuleSources,
};
use no_mistakes_rule_kernel::validate_options::{
    finish, format_invalid_option, semantic_option_path, ConfigPath, NoOptions, OptionLocation,
    RuleValidator, Segment, ValidationContext,
};
use std::collections::BTreeMap;
use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

fn make_finding(rule: &str, file: &str, line: usize, message: &str) -> RuleFinding {
    RuleFinding {
        rule: rule.to_string(),
        file: file.to_string(),
        line,
        message: message.to_string(),
        import: None,
        target: None,
        causes: Vec::new(),
        uncovered_lines: Vec::new(),
    }
}

struct MemorySources {
    strict: BTreeMap<PathBuf, Result<Arc<str>, io::ErrorKind>>,
    lossy: BTreeMap<PathBuf, Arc<str>>,
    invalid_utf8_path: Option<PathBuf>,
}

impl RuleSources for MemorySources {
    fn read_path(&self, path: &Path) -> Result<Arc<str>, Arc<io::Error>> {
        if self.invalid_utf8_path.as_deref() == Some(path) {
            let err = String::from_utf8(b"line1\nline2\n\xffbad".to_vec()).unwrap_err();
            return Err(Arc::new(io::Error::new(io::ErrorKind::InvalidData, err)));
        }
        match self.strict.get(path) {
            Some(Ok(text)) => Ok(Arc::clone(text)),
            Some(Err(kind)) => Err(Arc::new(io::Error::new(*kind, "forced failure"))),
            None => Err(Arc::new(io::Error::new(io::ErrorKind::NotFound, "missing"))),
        }
    }

    fn read_source_path(&self, path: &Path) -> Result<Arc<str>, Arc<io::Error>> {
        self.lossy
            .get(path)
            .cloned()
            .ok_or_else(|| Arc::new(io::Error::new(io::ErrorKind::NotFound, "missing")))
    }
}

#[test]
fn findings_sort_dedup_and_serialize_optional_fields() {
    let mut with_cause = make_finding("demo", "b.ts", 2, "second");
    with_cause.import = Some("./dep".to_string());
    with_cause.target = Some("target".to_string());
    with_cause.causes.push(FindingCause {
        kind: "dynamic",
        file: "b.ts".to_string(),
        line: Some(2),
        callee: Some("helper".to_string()),
        detail: "computed".to_string(),
    });
    let json = serde_json::to_value(&with_cause).unwrap();
    assert_eq!(json["import"], "./dep");
    assert_eq!(json["target"], "target");
    assert_eq!(json["causes"][0]["callee"], "helper");

    let plain = make_finding("demo", "a.ts", 1, "first");
    let plain_json = serde_json::to_value(&plain).unwrap();
    assert!(plain_json.get("import").is_none());
    assert!(plain_json.get("target").is_none());
    assert!(plain_json.get("causes").is_none());

    let mut list = vec![with_cause.clone(), plain.clone(), plain.clone()];
    sort_findings(&mut list);
    assert_eq!(list.len(), 2);
    assert_eq!(list[0].file, "a.ts");

    let mut by_file = vec![
        make_finding("r", "z.ts", 1, "b"),
        make_finding("r", "a.ts", 1, "a"),
    ];
    sort_by_file(&mut by_file);
    assert_eq!(by_file[0].file, "a.ts");

    let mut by_file_msg = vec![
        make_finding("r", "a.ts", 1, "z"),
        make_finding("r", "a.ts", 1, "a"),
    ];
    sort_by_file_and_message(&mut by_file_msg);
    assert_eq!(by_file_msg[0].message, "a");
}

#[test]
fn file_diagnostics_routes_unanalyzable_policy_and_preserves_allow_audit() {
    let mut uncertain = make_finding("demo", "src/bad.ts", 1, "raw");
    uncertain.target = Some("unanalyzable".to_string());
    let normal = make_finding("demo", "src/ok.ts", 2, "raw");
    let allow_unused = make_finding(UNUSED_ALLOW_ENTRY, "src/ok.ts", 1, "keep original");

    let advised = route_application(
        Unanalyzable::Advise,
        Some("custom message"),
        vec![uncertain.clone(), normal.clone(), allow_unused.clone()],
        |_| true,
    );
    assert!(advised.has_failures());
    assert_eq!(advised.advisories.len(), 1);
    assert_eq!(advised.advisories[0].message, "custom message");
    assert_eq!(advised.findings.len(), 2);
    assert!(advised
        .findings
        .iter()
        .any(|f| f.rule == UNUSED_ALLOW_ENTRY && f.message == "keep original"));

    let ignored = route_application(Unanalyzable::Ignore, None, vec![uncertain.clone()], |_| {
        true
    });
    assert!(!ignored.has_failures());
    assert!(ignored.advisories.is_empty());

    let mut combined = AnalysisDiagnostics::default();
    combined.unanalyzable(Unanalyzable::Report, uncertain.clone());
    combined.append(advised);
    let ordered = sorted(combined);
    assert_eq!(ordered.findings[0].file, "src/bad.ts");

    let classified = ClassifiedInputFindings {
        findings: vec![normal],
        uncertainty: vec![uncertain],
    };
    assert_eq!(classified.findings.len(), 1);
    assert_eq!(classified.uncertainty.len(), 1);
    let _modes = (InputUncertainty::Read, InputUncertainty::ReadOrParse);
    assert_eq!(
        serde_json::to_string(&Unanalyzable::Advise).unwrap(),
        "\"advise\""
    );
}

#[test]
fn rule_ids_run_and_contexts_behave_deterministically() {
    let candidates = ["postgres-no-offset", "postgres-fk-index", "complexity"];
    assert_eq!(
        closest_rule_id("postgres-no-ofset", candidates.into_iter()),
        Some("postgres-no-offset")
    );
    assert_eq!(closest_rule_id("anything", std::iter::empty()), None);

    let a = make_finding("r", "a.ts", 1, "m");
    let b = make_finding("r", "b.ts", 1, "m");
    let finalized = finalize_findings(
        vec![b.clone(), a.clone(), a.clone(), a.clone()],
        vec![
            None,
            Some("src/a.ts".to_string()),
            Some("src/a.ts".to_string()),
            Some("src/other.ts".to_string()),
        ],
        vec![b.clone(), a.clone(), a.clone()],
    );
    assert_eq!(finalized.findings.len(), 3);
    assert_eq!(finalized.suppression_sources.len(), 3);
    assert_eq!(finalized.advisories, vec![a, b]);

    let files = [PathBuf::from("/repo/a.ts")];
    let sourced = SourcedRuleContext::new(Path::new("/repo"), &"cfg", &files, &"src");
    assert_eq!(sourced.root, Path::new("/repo"));
    assert_eq!(sourced.all_files.len(), 1);
    let prepared = PreparedRuleContext::new(Path::new("/repo"), &"cfg", &files, &"src", &42usize);
    assert_eq!(*prepared.facts, 42);
}

#[test]
fn source_access_reads_and_reports_utf8_and_io_failures() {
    let root = Path::new("/repo");
    let ok_path = PathBuf::from("/repo/src/ok.ts");
    let bad_utf8 = PathBuf::from("/repo/src/bad.ts");
    let denied = PathBuf::from("/repo/src/denied.ts");
    let sources = Arc::new(MemorySources {
        strict: BTreeMap::from([
            (ok_path.clone(), Ok(Arc::<str>::from("export const x = 1;"))),
            (denied.clone(), Err(io::ErrorKind::PermissionDenied)),
        ]),
        lossy: BTreeMap::from([(
            bad_utf8.clone(),
            Arc::<str>::from("line1\nline2\n\u{fffd}bad"),
        )]),
        invalid_utf8_path: Some(bad_utf8.clone()),
    });

    assert_eq!(
        read_source(&sources, &ok_path).as_deref(),
        Some("export const x = 1;")
    );
    assert!(read_source(&sources, &denied).is_none());
    assert_eq!(
        read_language_source(&sources, &bad_utf8).as_deref(),
        Some("line1\nline2\n\u{fffd}bad")
    );
    assert!(checked_source(&sources, &ok_path, root, "demo").is_ok());

    let utf8_finding = checked_source(&sources, &bad_utf8, root, "demo").unwrap_err();
    assert_eq!(utf8_finding.file, "src/bad.ts");
    assert_eq!(utf8_finding.line, 3);
    assert_eq!(utf8_finding.target.as_deref(), Some("unanalyzable"));

    let io_err = io::Error::new(io::ErrorKind::PermissionDenied, "nope");
    assert!(invalid_utf8(&io_err).is_none());
    let io_finding = read_failure(root, &denied, "demo", &io_err);
    assert_eq!(io_finding.line, 1);
    assert!(io_finding.message.contains("cannot read source"));

    let parse_finding = unanalyzable_source(root, &ok_path, "demo", "unexpected token");
    assert_eq!(parse_finding.file, "src/ok.ts");
    assert!(parse_finding.message.contains("repair source syntax"));
}

#[test]
fn validate_options_and_config_paths_format_and_preserve_structure() {
    assert_eq!(
        format_invalid_option("demo", "max", 0, "a positive integer"),
        "Rule `demo` has invalid value 0 for `options.max`. Expected a positive integer."
    );
    assert!(finish(Vec::new()).is_ok());
    let err = finish(vec!["z error".to_string(), "a error".to_string()]).unwrap_err();
    assert_eq!(err.to_string(), "a error\nz error");

    let _: NoOptions = serde_json::from_str("{}").unwrap();
    assert!(serde_json::from_str::<NoOptions>(r#"{"extra":1}"#).is_err());

    let mut path = ConfigPath::default()
        .key("quoted.key")
        .key("with[brackets]")
        .index(2);
    assert_eq!(
        path.as_slice(),
        &[
            Segment::Key("quoted.key".into()),
            Segment::Key("with[brackets]".into()),
            Segment::Index(2),
        ]
    );
    assert_eq!(path.to_string(), "quoted.key.with[brackets][2]");
    assert_eq!(path.pop(), Some(Segment::Index(2)));

    let loc_err = OptionLocation::semantic(path.clone(), "bad option".to_string());
    assert_eq!(loc_err.to_string(), "bad option");
    let downcast = loc_err.downcast_ref::<OptionLocation>().unwrap();
    assert_eq!(downcast.path, path);

    assert_eq!(
        semantic_option_path("invalid `options.limits.max` value").to_string(),
        "options.limits.max"
    );
    assert_eq!(
        semantic_option_path("missing option threshold here").to_string(),
        "options.threshold"
    );
    assert_eq!(semantic_option_path("generic error").to_string(), "options");

    fn noop_validator(_rule: &(), _ctx: &ValidationContext<'_, ()>) -> anyhow::Result<()> {
        Ok(())
    }
    let entry: RuleValidator<(), ()> = ("demo", noop_validator);
    let ctx = ValidationContext {
        root: Path::new("/repo"),
        config: &(),
    };
    (entry.1)(&(), &ctx).unwrap();
}

#[test]
fn legacy_sql_policy_accepts_error_across_rule_families() {
    use no_mistakes_rule_kernel::config::analysis_policy::legacy::{
        canonical_sql_policy, legacy_policy, project_sql_policy, validate_low_alias,
    };
    use no_mistakes_rule_kernel::config::rules::RuleDef;

    for rule_name in [
        "postgres-require-query-annotation",
        "postgres-lock-reason",
        "postgres-bounded-statements",
    ] {
        let rule: RuleDef = serde_yaml::from_str(&format!(
            "rule: {rule_name}\noptions:\n  unanalyzableSql: error\n"
        ))
        .unwrap();
        assert_eq!(
            legacy_policy(&rule).unwrap(),
            Some(Unanalyzable::Error),
            "{rule_name}"
        );
        validate_low_alias(&rule).unwrap();
    }
    assert_eq!(project_sql_policy("error"), Some(Unanalyzable::Error));
    assert_eq!(
        canonical_sql_policy("postgres-bounded-statements", Unanalyzable::Error),
        "error"
    );
}
