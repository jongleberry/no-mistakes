use super::lines::{locate, parse, Seg};
use super::scopes::{
    enclosing_job, shape_detail, visit_action_scopes, visit_workflow_scopes, ScopeEvent,
};
use super::unused::{scan_scope, TrackedFiles};
use super::{scalar_text, Policy, RULE_ID};
use no_mistakes_rule_kernel::finding::RuleFinding;
use serde_yaml::{Mapping, Value};

mod shadowed;
mod state;
use state::{Ctx, Out};
mod unused_entry;

pub(super) fn check_parsed(
    rel: &str,
    source: &str,
    value: &Value,
    policy: &Policy,
) -> (Vec<RuleFinding>, Vec<RuleFinding>) {
    check_parsed_with_files(rel, source, value, policy, None)
}

pub(super) fn check_parsed_with_files(
    rel: &str,
    source: &str,
    value: &Value,
    policy: &Policy,
    tracked: Option<&dyn TrackedFiles>,
) -> (Vec<RuleFinding>, Vec<RuleFinding>) {
    let parsed = parse(source);
    let ctx = Ctx {
        rel,
        doc: parsed.as_ref(),
        policy,
        root: value,
        tracked,
    };
    let mut out = Out::default();
    let mut visit = |event: ScopeEvent<'_>| match event {
        ScopeEvent::Mapping { owner, path, scope } => {
            judge(&ctx, owner, path, scope, &mut out);
        }
        ScopeEvent::Unanalyzable {
            path,
            target,
            description,
        } => {
            out.undecidable.push(RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: RULE_ID.to_string(),
                file: rel.to_string(),
                line: locate(ctx.doc, path),
                message: format!(
                    "{rel}: {description}, which cannot be checked statically. Write literal workflow mappings and step sequences so the env policy can verify them, or suppress this line."
                ),
                import: None,
                target: Some(target.to_string()),
            });
        }
    };
    visit_workflow_scopes(value, &mut visit);
    visit_action_scopes(value, &mut visit);
    (out.findings, out.undecidable)
}

fn judge(ctx: &Ctx<'_>, owner: &Mapping, path: &[Seg], scope: &str, out: &mut Out) {
    let Some(raw_env) = owner.get("env") else {
        return;
    };
    if raw_env.is_null() {
        return;
    }
    let rel = ctx.rel;
    let Some(env) = raw_env.as_mapping() else {
        let mut at = path.to_vec();
        at.push(Seg::Key("env".into()));
        let detail = shape_detail(raw_env, "a non-mapping value");
        out.undecidable.push(RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: RULE_ID.to_string(),
            file: rel.to_string(),
            line: locate(ctx.doc, &at),
            message: format!(
                "{rel}: {scope} sets `env` to `{detail}`, which cannot be checked statically. Write a literal `env:` mapping so the env policy can verify it, or suppress this line."
            ),
            import: None,
            target: Some("env".to_string()),
        });
        return;
    };
    if env.contains_key("<<") {
        let mut at = path.to_vec();
        at.extend([Seg::Key("env".into()), Seg::Key("<<".into())]);
        out.undecidable.push(RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: RULE_ID.to_string(),
            file: rel.to_string(),
            line: locate(ctx.doc, &at),
            message: format!(
                "{rel}: {scope} `env` uses YAML merge key `<<`, which cannot be checked statically. Write literal `env:` entries so the env policy can verify them, or suppress this line."
            ),
            import: None,
            target: Some("env".to_string()),
        });
    }
    let unused_scan = ctx
        .policy
        .unused
        .as_ref()
        .and(ctx.tracked)
        .map(|tracked| scan_scope(owner, ctx.root, tracked, enclosing_job(ctx.root, path)));
    let shadowed = shadowed::nested_env_names(owner);
    for (key, value) in env {
        let Some(name) = key.as_str() else {
            continue;
        };
        if name == "<<" {
            continue;
        }
        if let Some((message, is_undecidable)) = unused_entry::message(
            rel,
            scope,
            name,
            ctx.policy.unused.as_ref(),
            unused_scan.as_ref(),
            shadowed.contains(name),
        ) {
            let mut at = path.to_vec();
            at.push(Seg::Key("env".into()));
            at.push(Seg::Key(name.into()));
            let target = if is_undecidable {
                &mut out.undecidable
            } else {
                &mut out.findings
            };
            target.push(RuleFinding {
                causes: Vec::new(),
                uncovered_lines: Vec::new(),
                rule: RULE_ID.to_string(),
                file: rel.to_string(),
                line: locate(ctx.doc, &at),
                message,
                import: None,
                target: Some(name.to_string()),
            });
        }
        let mut undecidable = false;
        let message = if ctx.policy.forbidden.iter().any(|f| f == name) {
            format!(
                "{rel}: {scope} sets forbidden env `{name}`. Remove `{name}` from `env:`. The env policy forbids it because it changes tool or shell behavior."
            )
        } else if let Some(expected) = ctx.policy.required.get(name) {
            let got = scalar_text(value);
            if got.as_deref().is_some_and(|text| text.contains("${{")) {
                undecidable = true;
                format!(
                    "{rel}: {scope} sets env `{name}` to the expression `{}`, which cannot be checked statically. Write the literal `{expected}` so the env policy can verify it, or suppress this line if the expression always resolves to it.",
                    got.unwrap_or_default()
                )
            } else if got.as_deref() == Some(expected.as_str()) {
                continue;
            } else {
                let got = got.unwrap_or_else(|| "a non-scalar value".into());
                format!(
                    "{rel}: {scope} sets env `{name}` to `{got}`. Set `{name}` to `{expected}`. The env policy requires this value wherever it is set."
                )
            }
        } else {
            continue;
        };
        let mut at = path.to_vec();
        at.push(Seg::Key("env".into()));
        at.push(Seg::Key(name.into()));
        let target = if undecidable {
            &mut out.undecidable
        } else {
            &mut out.findings
        };
        target.push(RuleFinding {
            causes: Vec::new(),
            uncovered_lines: Vec::new(),
            rule: RULE_ID.to_string(),
            file: rel.to_string(),
            line: locate(ctx.doc, &at),
            message,
            import: None,
            target: Some(name.to_string()),
        });
    }
}
