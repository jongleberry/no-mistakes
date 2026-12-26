use super::*;

#[test]
fn only_literal_identifier_templates_are_summarized_as_templates() {
    let facts = extract("exports.ts");
    assert!(matches!(
        summary(&facts, "plain"),
        Some(HelperSummary::Static(_))
    ));
    for name in [
        "arrow",
        "repeated",
        "multiline",
        "withBlockBody",
        "visibleByDefault",
        "expression",
        "blockArrow",
    ] {
        assert!(
            matches!(summary(&facts, name), Some(HelperSummary::Template(_))),
            "{name}"
        );
    }
    for name in [
        "withDefault",
        "withRest",
        "withOptional",
        "withDestructuring",
        "withExpression",
        "withOtherName",
        "withStatement",
        "asynchronous",
        "withTag",
        "generated",
        "mismatched",
        "asyncArrow",
        "noInterpolation",
        "reassigned",
    ] {
        assert!(summary(&facts, name).is_none(), "{name} must stay opaque");
    }
}

#[test]
fn a_helper_body_can_call_a_literal_identifier_template() {
    let facts = extract("exports.ts");
    let origin = Path::new("/exports.ts");
    let filled = summary(&facts, "viaArrow")
        .expect("viaArrow")
        .fill(&literals(&[]), origin, origin)
        .expect("static");
    assert_eq!(filled.sql, "(l.x IS NULL)");
}

#[test]
fn parameters_are_spliced_wherever_they_are_interpolated() {
    let facts = extract("exports.ts");
    let origin = Path::new("/exports.ts");
    let fill = |name: &str, args: &[&str]| {
        summary(&facts, name)
            .expect(name)
            .fill(&literals(args), origin, origin)
            .map(|filled| filled.sql)
    };
    assert_eq!(fill("arrow", &["a.b"]).as_deref(), Some("(a.b IS NULL)"));
    assert_eq!(
        fill("repeated", &["x", "y"]).as_deref(),
        Some("x = y AND x IS NOT NULL")
    );
    // Arity must match exactly, and every argument must be a literal.
    assert_eq!(fill("arrow", &[]), None);
    assert_eq!(fill("arrow", &["a", "b"]), None);
    for hostile in [
        "multi\nline",
        "carriage\rreturn",
        "mark\u{10FFFE}",
        "marker\u{10FFFF}",
    ] {
        assert_eq!(fill("arrow", &[hostile]), None, "{hostile:?}");
    }
    let scalar = ImportedSite {
        local: "helper".into(),
        member: None,
        kind: crate::embedded::helpers::SiteKind::Sql,
        args: vec![SiteArg::Scalar],
        value_used: false,
        line: 1,
        constant: None,
        given: Vec::new(),
    };
    let template = summary(&facts, "arrow").expect("arrow");
    assert!(template.fill(&scalar, origin, origin).is_none());
}

#[test]
fn substituted_text_keeps_the_templates_physical_lines_and_module() {
    let facts = extract("exports.ts");
    let origin = Path::new("/exports.ts");
    let filled = summary(&facts, "multiline")
        .expect("multiline")
        .fill(&literals(&["a.b", "much.longer.column"]), origin, origin)
        .expect("filled");
    assert_eq!(
        filled.sql,
        "(a.b IS NULL\n    OR much.longer.column IS NULL\n    AND EXISTS (SELECT 1 FROM t))"
    );
    let source = std::fs::read_to_string(fixture("exports.ts")).expect("fixture");
    let first = source
        .lines()
        .position(|line| line.contains("return `(${column} IS NULL"))
        .expect("line") as u32
        + 1;
    let line_of = |needle: &str| {
        let offset = filled.sql.find(needle).expect(needle);
        origin_at(
            &filled.positions,
            filled.line,
            coordinate(&filled.sql, offset),
        )
    };
    let module = Some(origin.to_path_buf());
    assert_eq!(line_of("(a.b"), (first, module.clone()));
    assert_eq!(line_of("OR much"), (first + 1, module.clone()));
    // No caller location was recorded, so the spliced text keeps the template line.
    assert_eq!(line_of("much.longer"), (first + 1, module.clone()));
    assert_eq!(line_of("EXISTS"), (first + 2, module));
}

#[test]
fn spliced_literals_are_credited_to_the_caller_not_the_placeholder() {
    let facts = extract("exports.ts");
    let helper = Path::new("/exports.ts");
    let caller = Path::new("/caller.mts");
    let site = ImportedSite {
        local: "arrow".into(),
        member: None,
        kind: crate::embedded::helpers::SiteKind::Sql,
        args: vec![SiteArg::Literal(LiteralArg {
            text: "OFFSET 40".into(),
            line: 12,
            origin: 80,
        })],
        value_used: false,
        line: 12,
        constant: None,
        given: Vec::new(),
    };
    let filled = summary(&facts, "arrow")
        .expect("arrow")
        .fill(&site, helper, caller)
        .expect("filled");
    assert_eq!(filled.sql, "(OFFSET 40 IS NULL)");
    let line_of = |needle: &str| {
        let offset = filled.sql.find(needle).expect(needle);
        origin_at(
            &filled.positions,
            filled.line,
            coordinate(&filled.sql, offset),
        )
    };
    // The literal's bytes read from the caller. The helper's own text does not.
    assert_eq!(line_of("OFFSET 40"), (12, Some(caller.to_path_buf())));
    let source = std::fs::read_to_string(fixture("exports.ts")).expect("fixture");
    let template_line = source
        .lines()
        .position(|line| line.contains("=> `(${column} IS NULL)`"))
        .expect("arrow") as u32
        + 1;
    assert_eq!(
        line_of("IS NULL"),
        (template_line, Some(helper.to_path_buf()))
    );
}

#[test]
fn nested_template_helpers_expand_and_reject_unreadable_forms() {
    let facts = extract("nested_templates.ts");
    let origin = Path::new("/nested_templates.ts");
    let fill = |name: &str, args: &[&str]| {
        summary(&facts, name)
            .expect(name)
            .fill(&literals(args), origin, origin)
            .map(|filled| filled.sql)
    };
    assert_eq!(
        fill("auditDigestExpr", &["art", "aud"]).as_deref(),
        Some("encode(art.body_hash, 'hex') ||\n    CASE WHEN aud.state = 'hold' THEN ':held' ELSE '' END")
    );
    assert_eq!(
        fill("wrappedAuditDigest", &["art", "aud"]).as_deref(),
        Some("COALESCE(encode(art.body_hash, 'hex') ||\n    CASE WHEN aud.state = 'hold' THEN ':held' ELSE '' END, '')")
    );
    assert_eq!(
        fill("outerFilter", &["art", "aud"]).as_deref(),
        Some("art.code = aud.ref AND art.active")
    );
    assert_eq!(
        fill("nestedArgCall", &["art"]).as_deref(),
        Some("(encode(art.body_hash, 'hex')) IS NOT NULL")
    );
    // Exact physical lines: inner helper text keeps inner line, outer keeps outer.
    let wrapped = summary(&facts, "wrappedAuditDigest")
        .expect("wrappedAuditDigest")
        .fill(&literals(&["art", "aud"]), origin, origin)
        .expect("filled");
    let source = std::fs::read_to_string(fixture("nested_templates.ts")).expect("fixture");
    let line_of_src = |needle: &str| {
        source
            .lines()
            .position(|line| line.contains(needle))
            .expect(needle) as u32
            + 1
    };
    let line_of_sql = |needle: &str| {
        let offset = wrapped.sql.find(needle).expect(needle);
        origin_at(
            &wrapped.positions,
            wrapped.line,
            coordinate(&wrapped.sql, offset),
        )
        .0
    };
    assert_eq!(line_of_sql("COALESCE("), line_of_src("return `COALESCE("));
    assert_eq!(line_of_sql("encode("), line_of_src("return `encode("));
    assert_eq!(line_of_sql("CASE WHEN"), line_of_src("CASE WHEN"));
    // Unreadable or bounded-out forms stay None (not summarized as Template).
    for name in [
        "unknownInner",
        "dynamicArg",
        "shadowedParam",
        "wrongArity",
        "optionalCall",
        "newlineLiteral",
        "memberCall",
        "cycleA",
        "cycleB",
        "selfCycle",
        "dup128",
        "dollarDirect",
        "dollarInner",
        "dollarBeforeLock",
        "leaf8",
        "leaf9",
        "root8",
        "root9",
    ] {
        assert!(
            !matches!(summary(&facts, name), Some(HelperSummary::Template(_))),
            "{name} must not summarize as a template"
        );
    }
    for name in ["leaf7", "root7"] {
        assert_eq!(fill(name, &["art"]).as_deref(), Some("art"), "{name}");
    }
}
