use super::regions::{display_name, split_separator, LoopCall, Origin, Scan, Target};
use super::{Ctx, Sink};
use no_mistakes_rule_kernel::finding::RuleFinding;
use std::collections::HashMap;

mod emit;
mod helper_index;
use emit::{proven, suppressed, suppressed_file, unproven};
use helper_index::index_functions;

pub fn project(file: &str, text: Option<&str>, extension: &str, ctx: &Ctx<'_>) -> Vec<RuleFinding> {
    let Some(source) = text else {
        return unreadable(file, ctx);
    };
    let scan = super::regions::scan(source, extension);
    if scan.unparseable {
        return unreadable(file, ctx);
    }
    project_scan(file, &scan, ctx)
}

pub(super) fn project_scan(file: &str, scan: &Scan, ctx: &Ctx<'_>) -> Vec<RuleFinding> {
    let functions = index_functions(scan);
    let mut findings = Vec::new();
    for call in &scan.loops {
        let Some(outcome) = classify_loop(
            call,
            &functions,
            &scan.shadows,
            scan.generators.contains(&call.callee)
                || (!call.awaited && scan.async_functions.contains(&call.callee)),
            ctx.sinks,
        ) else {
            continue;
        };
        if suppressed(
            ctx,
            file,
            &call.callee,
            call.line,
            display_name(&call.function),
        ) {
            continue;
        }
        match outcome {
            Outcome::Proven { kind, path } => findings.push(proven(
                file,
                call.line,
                &call.callee,
                call.construct,
                &kind,
                &path,
                ctx.message,
            )),
            Outcome::Unproven => {
                findings.extend(unproven(file, call.line, &call.callee, call.construct, ctx));
            }
        }
    }
    findings
}

pub(super) fn unreadable(file: &str, ctx: &Ctx<'_>) -> Vec<RuleFinding> {
    if suppressed_file(ctx, file) {
        return Vec::new();
    }
    unproven(file, 1, file, "file", ctx).into_iter().collect()
}

enum Outcome {
    Proven { kind: String, path: String },
    Unproven,
}

fn classify_loop(
    call: &LoopCall,
    functions: &HashMap<String, Result<Vec<Target>, ()>>,
    shadows: &[(String, Vec<String>)],
    deferred: bool,
    sinks: &[Sink],
) -> Option<Outcome> {
    let function = &call.function;
    let callee = &call.callee;
    let target = call.resolved.as_ref();
    match kind_of(
        target.map_or(callee.as_str(), |t| &t.name),
        target.map_or(Origin::Named, |t| t.origin),
        sinks,
    ) {
        Kind::Sink { kind, export } => Some(Outcome::Proven {
            kind: kind.to_string(),
            path: format!("{} → {export}", display_name(function)),
        }),
        Kind::Clean => None,
        Kind::Receiver => Some(Outcome::Unproven),
        Kind::Bare if call.shadowed || shadowed(shadows, function, callee) => {
            Some(Outcome::Unproven)
        }
        Kind::Bare => match visible_function(functions, function, callee) {
            Some(Ok(calls)) => match function_reach(calls, sinks) {
                Reach::Sink { .. } if deferred => Some(Outcome::Unproven),
                Reach::Sink { kind, export } => Some(Outcome::Proven {
                    kind,
                    path: format!("{} → {callee} → {export}", display_name(function)),
                }),
                Reach::Clean => None,
                Reach::Unproven => Some(Outcome::Unproven),
            },
            Some(Err(())) | None => Some(Outcome::Unproven),
        },
    }
}

fn visible_function<'a>(
    functions: &'a HashMap<String, Result<Vec<Target>, ()>>,
    caller: &str,
    reused_workflow: &str,
) -> Option<&'a Result<Vec<Target>, ()>> {
    if let Some((_, scope)) = caller.split_once("\0scope:") {
        return functions.get(&format!("{reused_workflow}\0scope:{scope}"));
    }
    functions.get(reused_workflow)
}

fn shadowed(shadows: &[(String, Vec<String>)], function: &str, callee: &str) -> bool {
    let mut rows = shadows.iter().filter(|(name, _)| name == function);
    match (rows.next(), rows.next()) {
        (Some((_, names)), None) => names.iter().any(|name| name == "*" || name == callee),
        (Some(_), Some(_)) => true,
        (None, _) => false,
    }
}

enum Kind<'a> {
    Sink { kind: &'a str, export: &'a str },
    Clean,
    Bare,
    Receiver,
}

fn kind_of<'a>(callee: &str, origin: Origin, sinks: &'a [Sink]) -> Kind<'a> {
    if split_separator(callee).is_none() {
        return Kind::Bare;
    }
    let normalized = normalize(callee);
    let mut same_module = false;
    for sink in sinks {
        let Some(rest) = normalized
            .strip_prefix(&normalize(&sink.module))
            .and_then(|rest| rest.strip_prefix('.'))
        else {
            continue;
        };
        if rest == normalize(&sink.export) {
            return Kind::Sink {
                kind: &sink.kind,
                export: &sink.export,
            };
        }
        // A named import from db.helpers is not an export of db.
        same_module |= origin != Origin::Imported || !rest.contains('.');
    }
    if same_module || origin == Origin::StandardLibrary {
        Kind::Clean
    } else {
        Kind::Receiver
    }
}

enum Reach {
    Sink { kind: String, export: String },
    Clean,
    Unproven,
}

fn function_reach(calls: &[Target], sinks: &[Sink]) -> Reach {
    let mut unproven = false;
    for callee in calls {
        match kind_of(&callee.name, callee.origin, sinks) {
            Kind::Sink { kind, export } => {
                return Reach::Sink {
                    kind: kind.to_string(),
                    export: export.to_string(),
                };
            }
            Kind::Clean => {}
            Kind::Bare | Kind::Receiver => unproven = true,
        }
    }
    if unproven {
        Reach::Unproven
    } else {
        Reach::Clean
    }
}

fn normalize(head: &str) -> String {
    head.replace("::", ".").replace(['\\', '/'], ".")
}
