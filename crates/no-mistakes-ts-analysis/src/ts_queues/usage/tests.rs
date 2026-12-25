use super::*;
use std::path::PathBuf;

fn queue_fixture_source(name: &str) -> String {
    let path = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/ast-snippets/ts-queues/fixture")
        .join(name);
    std::fs::read_to_string(path).expect("queue fixture source must be readable")
}

// ── Enqueue calls ────────────────────────────────────────────────────────

#[test]
fn detects_add_call_with_job_name() {
    let src = r#"
import { emailsQueue } from './queues.mts';
emailsQueue.add('sendWelcome', { userId });
"#;
    let usage = extract_queue_usage(src);
    assert_eq!(usage.enqueue_calls.len(), 1);
    let call = &usage.enqueue_calls[0];
    assert_eq!(call.binding, "emailsQueue");
    assert_eq!(call.job.as_deref(), Some("sendWelcome"));
    assert_eq!(call.line, 3);
}

#[test]
fn detects_add_call_dynamic_job_is_none() {
    let src = r#"
import { q } from './queues.mts';
q.add(jobType, payload);
"#;
    let usage = extract_queue_usage(src);
    assert_eq!(usage.enqueue_calls.len(), 1);
    assert_eq!(usage.enqueue_calls[0].job, None);
}

#[test]
fn detects_add_bulk_call() {
    let src = r#"
import { q } from './queues.mts';
q.addBulk([{ name: 'jobA', data: {} }, { name: 'jobB', data: {} }]);
"#;
    let usage = extract_queue_usage(src);
    assert_eq!(usage.enqueue_calls.len(), 2);
    assert_eq!(usage.enqueue_calls[0].job.as_deref(), Some("jobA"));
    assert_eq!(usage.enqueue_calls[1].job.as_deref(), Some("jobB"));
}

#[test]
fn captures_imports() {
    let src = r#"
import { emailsQueue } from './queues.mts';
import { other } from './other.mts';
"#;
    let usage = extract_queue_usage(src);
    assert!(usage
        .imports
        .contains(&("emailsQueue".to_string(), "./queues.mts".to_string())));
    assert!(usage
        .imports
        .contains(&("other".to_string(), "./other.mts".to_string())));
}

// ── Worker declarations ──────────────────────────────────────────────────

#[test]
fn detects_new_worker_with_queue_name() {
    let src = r#"
import * as processors from './processors.mts';
import { Worker } from 'glide-mq';
export const w = new Worker('emails', (job) => processors[job.name](job.data));
"#;
    let usage = extract_queue_usage(src);
    assert_eq!(usage.worker_declarations.len(), 1);
    let w = &usage.worker_declarations[0];
    assert_eq!(w.queue_name.as_deref(), Some("emails"));
    assert_eq!(w.processors_specifiers, ["./processors.mts"]);
}

#[test]
fn worker_without_processors_import() {
    let src = r#"
export const w = new Worker('emails', (job) => doStuff(job));
"#;
    let usage = extract_queue_usage(src);
    assert_eq!(usage.worker_declarations.len(), 1);
    let w = &usage.worker_declarations[0];
    assert_eq!(w.queue_name.as_deref(), Some("emails"));
    assert!(w.processors_specifiers.is_empty());
}

#[test]
fn worker_dynamic_queue_name() {
    let src = r#"
export const w = new Worker(QUEUE_NAME, handler);
"#;
    let usage = extract_queue_usage(src);
    assert_eq!(usage.worker_declarations.len(), 1);
    assert_eq!(usage.worker_declarations[0].queue_name, None);
}

// ── Mixed source ──────────────────────────────────────────────────────────

#[test]
fn handles_mixed_source() {
    let src = r#"
import { emailsQueue } from './queues.mts';
import * as processors from './processors.mts';
export const enqueueSendWelcome = (id: string) => {
  emailsQueue.add('sendWelcome', { id }).catch(console.error);
};
export const worker = new Worker('emails', (job) => processors[job.name](job.data));
"#;
    let usage = extract_queue_usage(src);
    assert_eq!(usage.enqueue_calls.len(), 1);
    assert_eq!(usage.enqueue_calls[0].job.as_deref(), Some("sendWelcome"));
    assert_eq!(usage.worker_declarations.len(), 1);
    assert_eq!(
        usage.worker_declarations[0].queue_name.as_deref(),
        Some("emails")
    );
}

#[test]
fn fixture_walks_nested_queue_usage_shapes() {
    let source = queue_fixture_source("usage-walk-all.ts");
    let usage = extract_queue_usage(&source);

    assert!(usage.imports.contains(&(
        "defaultQueue".to_string(),
        "./default-queue.mts".to_string()
    )));
    assert!(usage
        .imports
        .contains(&("emailsQueue".to_string(), "./queues.mts".to_string())));

    let jobs: Vec<_> = usage
        .enqueue_calls
        .iter()
        .filter_map(|call| call.job.as_deref())
        .collect();
    for expected in [
        "top",
        "returned",
        "block",
        "if",
        "else",
        "try",
        "catch",
        "function",
        "arrow",
        "bulk",
        "nested-arg",
        "casted",
        "nonnull",
        "awaited",
    ] {
        assert!(jobs.contains(&expected), "missing enqueue job {expected}");
    }
    assert!(usage
        .enqueue_calls
        .iter()
        .any(|call| call.binding == "defaultQueue" && call.job.is_none()));

    assert_eq!(usage.worker_declarations.len(), 2);
    assert!(usage.worker_declarations.iter().any(|worker| {
        worker.queue_name.as_deref() == Some("emails")
            && worker.processors_specifiers == ["./processors.mts"]
    }));
    assert!(usage
        .worker_declarations
        .iter()
        .any(|worker| worker.queue_name.is_none()));
}

#[test]
fn no_queue_usage_in_plain_source() {
    let src = r#"
export const foo = () => 42;
"#;
    let usage = extract_queue_usage(src);
    assert!(usage.enqueue_calls.is_empty());
    assert!(usage.worker_declarations.is_empty());
}

#[test]
fn ignores_malformed_bulk_workers_and_member_call_shapes() {
    let src = r#"
import { q } from './queues.mts';
q.addBulk([{ data: {} }, notObject, { name: dynamicName }]);
q.addBulk([{ ...record }]);
q.addBulk(dynamicJobs);
nested.q.add('ignored', {});
new ns.Worker('emails', handler);
new Worker(...workerArgs);
try {
  q.add('try-job', {});
} catch {
  q.add('catch-job', {});
}
"#;
    let usage = extract_queue_usage(src);
    let jobs: Vec<_> = usage
        .enqueue_calls
        .iter()
        .filter_map(|call| call.job.as_deref())
        .collect();
    assert!(jobs.contains(&"try-job"));
    assert!(jobs.contains(&"catch-job"));
    assert!(!jobs.contains(&"ignored"));
    assert_eq!(usage.worker_declarations.len(), 1);
    assert_eq!(usage.worker_declarations[0].queue_name, None);
}

/// Parses the fixture by its own name, so that a TSX one keeps its JSX. The
/// result is the same whether or not the caller has the scoping already.
fn fixture_usage(name: &str) -> QueueUsage {
    let source = queue_fixture_source(name);
    let allocator = Allocator::default();
    let path = PathBuf::from(name);
    let source_type = SourceType::from_path(&path).expect("fixture has a known extension");
    let parsed = no_mistakes_ts_facts::ast::parse(&path, &allocator, &source, source_type);
    let usage = extract_queue_usage_from_program(&parsed.program, &source, None);
    let semantic = oxc_semantic::SemanticBuilder::new()
        .build(&parsed.program)
        .semantic;
    let scoped =
        extract_queue_usage_from_program(&parsed.program, &source, Some(semantic.scoping()));
    assert_eq!(usage.enqueue_calls, scoped.enqueue_calls);
    assert_eq!(usage.worker_declarations, scoped.worker_declarations);
    usage
}

#[test]
fn a_worker_is_linked_to_the_processors_its_handler_uses() {
    let usage = fixture_usage("usage-worker-processors.ts");
    let linked: Vec<_> = usage
        .worker_declarations
        .iter()
        .map(|worker| {
            let modules = worker.processors_specifiers.iter();
            let modules: Vec<_> = modules.filter_map(|m| m.split('/').nth(1)).collect();
            (
                worker.queue_name.as_deref().unwrap_or("?"),
                modules.join("+"),
            )
        })
        .collect();
    let (email, sms, both) = ("email", "sms", "email+sms");
    let expected = [
        ("inline", email),
        ("module", sms),
        ("both", both),
        ("function", email),
        ("function-again", email),
        ("chain", sms),
        ("registry", both),
        ("class", sms),
        ("locals", email),
        // The handler does not show which module it uses.
        ("parameter", both),
        ("parameter-and-module", sms),
        ("type-only", email),
        ("imported", both),
        ("member", both),
        ("missing", both),
        ("spread", both),
        ("?", both),
        // A followed variable can hold more than its declaration shows: what
        // it is assigned, and what a call it is passed to uses.
        ("passed", both),
        ("member-written", both),
        ("nested-written", both),
        ("reassigned", both),
        ("declared-empty", both),
        ("spread-argument", email),
        ("filled-by-the-callee", both),
        // What a method is given stays in the binding.
        ("map-set", both),
        ("list-push", both),
        ("nested-set", both),
        ("method-without-a-module", email),
        // What handlers share does not join their modules.
        ("logger", email),
        ("logger-sms", sms),
        ("database", email),
        ("handed-on", email),
        ("handed-on-sms", sms),
        ("wrapped", email),
        ("wrapped-sms", sms),
        // A call can put one argument into another, but not its own processor.
        ("filled", both),
        ("given-to-a-processor", email),
        ("loop", both),
        ("destructured", both),
        ("default", both),
        // What a call puts into a member stays in the binding of that member.
        ("member-passed", both),
        ("deep-member-passed", both),
        ("optional-member-passed", both),
        ("shared-member", email),
        ("shared-member-sms", sms),
        // Another member does not have it, unless the file does not show that.
        ("other-member", email),
        ("both-members", both),
        ("any-member", both),
        ("whole-binding", both),
        ("read-by-a-member", both),
        ("not-a-literal", both),
        // A member that is read as a value is only that member.
        ("passed-member", email),
        ("guarded-member", email),
        ("factory-member", email),
        ("method-of-member", email),
        ("unknown-method", both),
        ("shared-logger", email),
        // The whole path is compared.
        ("deeper-member", email),
        ("deeper-passed", email),
        ("outer-member", both),
        // The declaration of the whole object is always followed.
        ("same-deeper-member", both),
        // A call on what a member's call returns reads that member only.
        ("chained-catch", email),
        ("chained-then", email),
        ("chained-deeper", email),
        ("chained-new", email),
        ("chained-whole", both),
        ("tagged-method", both),
        // What a call was given as a member only adds.
        ("unnamed-member", both),
        ("unnamed-literal-member", both),
        ("member-to-helper", both),
        ("member-filled-by-the-callee", both),
    ];
    let expected: Vec<_> = expected.map(|(q, m)| (q, m.to_string())).to_vec();
    assert_eq!(linked, expected);
}

#[test]
fn add_bulk_reads_the_jobs_a_map_callback_returns() {
    let usage = fixture_usage("usage-bulk-map.ts");
    assert_eq!(
        enqueued(&usage),
        vec![
            (3, "object-body"),
            (4, "early-return"),
            (4, "block-return"),
            (17, "function-return"),
            (20, "then"),
            (20, "else"),
            (21, "wrapped"),
            (22, "?"),
        ]
    );
}

fn enqueued(usage: &QueueUsage) -> Vec<(u32, &str)> {
    let calls = usage.enqueue_calls.iter();
    calls
        .filter(|call| !call.receiver_hidden)
        .map(|call| (call.line, call.job.as_deref().unwrap_or("?")))
        .collect()
}

#[test]
fn every_syntax_form_gives_its_producer_and_worker() {
    let usage = fixture_usage("usage-walk-forms.tsx");
    let expected = vec![
        (4, "for"),
        (5, "for-of"),
        (6, "for-in"),
        (7, "while"),
        (8, "do"),
        (14, "switch-case"),
        (17, "switch-default"),
        (21, "try"),
        (23, "catch"),
        (25, "finally"),
        (30, "class-method"),
        (32, "class-field"),
        (34, "static-block"),
        (39, "export-default"),
        (43, "function-expression"),
        (46, "new-promise"),
        (47, "array"),
        (48, "object-member"),
        (49, "option-member"),
        (50, "conditional-then"),
        (50, "conditional-else"),
        (51, "logical"),
        (53, "assignment"),
        (54, "template"),
        (55, "void"),
        (56, "optional-call"),
        (57, "jsx-handler"),
        (60, "wrapped"),
        (64, "worker-handler"),
    ];
    assert_eq!(enqueued(&usage), expected);
    let workers = usage.worker_declarations.iter();
    let workers: Vec<_> = workers.map(|w| (w.line, w.queue_name.as_deref())).collect();
    let expected = vec![(63, Some("emails")), (68, Some("nested")), (71, None)];
    assert_eq!(workers, expected);
}

#[test]
fn a_name_that_hides_an_import_gives_no_producer() {
    let usage = fixture_usage("usage-walk-shadowed.ts");
    assert_eq!(
        enqueued(&usage),
        vec![
            (71, "not-imported"),
            (74, "after-scopes"),
            (75, "after-scopes-named"),
        ]
    );
    // The hidden calls stay, marked, for test planning.
    let hidden = usage.enqueue_calls.iter();
    let hidden = hidden.filter(|call| call.receiver_hidden).count();
    assert_eq!(hidden, usage.enqueue_calls.len() - 3);
    assert_eq!(hidden, 15);
}
