use super::*;
use crate::extract_factory::index::test_hook::take_program_visits;
use crate::extract_model::{RateLimitExport, RateLimitSiteKind};
use oxc_allocator::Allocator;
use oxc_parser::Parser;
use oxc_span::SourceType;

#[test]
fn object_bindings_share_the_processor_pass_and_index_only_on_lookup() {
    let allocator = Allocator::default();
    let fixture = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../test-cases/queue-ast-hop");
    for (file, visits, indexed) in [
        ("invalid-job-id/fixture/configured-enqueue.ts", 1, false),
        ("returned-uses/fixture/direct.ts", 1, false),
        ("returned-uses/fixture/shadow.ts", 1, false),
        ("job-options-unset/fixture/nonconsumer.ts", 1, false),
        ("glide-exported-publishers/fixture/src/index.ts", 1, false),
        ("priority-mix/fixture/queues.ts", 1, true),
        ("job-scheduler-template/fixture/plain.ts", 1, false),
        ("early-commonjs/fixture/src/plain.js", 1, false),
        ("job-scheduler-template/fixture/orders.ts", 1, true),
    ] {
        let path = fixture.join(file);
        let source = std::fs::read_to_string(&path).unwrap();
        let parsed = Parser::new(&allocator, &source, SourceType::ts()).parse();
        assert!(parsed.diagnostics.is_empty(), "{file}");
        let roles = Default::default();
        take_program_visits();
        let visitor =
            extract_queue_facts(&path, &source, &parsed.program, &[], &roles, false, None);
        assert_eq!(take_program_visits(), visits, "{file}");
        assert_eq!(visitor.object_bindings.is_indexed(), indexed, "{file}");
    }
}

#[test]
fn commonjs_scheduler_records_template_job() {
    let allocator = Allocator::default();
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/queue-ast-hop/commonjs-receivers/fixture/src/schedule.js");
    let source = std::fs::read_to_string(&path).unwrap();
    let parsed = Parser::new(&allocator, &source, SourceType::mjs()).parse();
    assert!(parsed.diagnostics.is_empty());
    let semantic = oxc_semantic::SemanticBuilder::new().build(&parsed.program);
    let roles = Default::default();
    let visitor = extract_queue_facts(
        &path,
        &source,
        &parsed.program,
        &[],
        &roles,
        false,
        Some(semantic.semantic.scoping()),
    );
    assert_eq!(visitor.facts.job_option_sites.len(), 1);
    assert_eq!(
        visitor.facts.job_option_sites[0].job.as_deref(),
        Some("daily")
    );
}

#[test]
fn forward_scheduler_bindings_and_worker_processors_are_prepared_together() {
    let allocator = Allocator::default();
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/queue-ast-hop/scheduler-binding-pass/fixture/forward.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let parsed = Parser::new(&allocator, &source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty());
    let roles = Default::default();
    take_program_visits();
    let visitor = extract_queue_facts(&path, &source, &parsed.program, &[], &roles, false, None);
    assert_eq!(visitor.facts.workers.len(), 1);
    assert!(visitor.facts.workers[0].local_processor);
    assert!(visitor.facts.workers[0].dispatch_read);
    assert!(visitor.facts.unresolved_processor_paths.is_empty());
    assert_eq!(visitor.facts.workers[0].jobs, ["pack"]);
    assert_eq!(take_program_visits(), 1);
    assert_eq!(
        visitor
            .facts
            .checks
            .iter()
            .filter(|check| check.kind == "scheduler-template-option")
            .map(|check| check.line)
            .collect::<Vec<_>>(),
        [14, 15]
    );
}

#[test]
fn computed_object_method_keys_make_rate_limit_classification_opaque() {
    let allocator = Allocator::default();
    let path = Path::new("computed-rate-limit-method.ts");
    let source = r#"
import { RateLimitError, Worker } from "bullmq";
declare const key: string;
const localHelper = { [key]() { return RateLimitError; } };
export const staticHelper = { RateLimitError() { return RateLimitError; } };
export default { [key]() { return RateLimitError; } };
export const worker = new Worker("widgets", async () => {
  throw localHelper.RateLimitError();
});
"#;
    let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty());
    let semantic = oxc_semantic::SemanticBuilder::new().build(&parsed.program);
    let roles = Default::default();
    let visitor = extract_queue_facts(
        path,
        source,
        &parsed.program,
        &[],
        &roles,
        false,
        Some(semantic.semantic.scoping()),
    );
    assert_eq!(
        visitor.facts.rate_limit_exports["default"],
        RateLimitExport::Opaque
    );
    assert_eq!(
        visitor.facts.rate_limit_exports["staticHelper"],
        RateLimitExport::NonQueue
    );
    assert!(visitor
        .facts
        .rate_limits
        .iter()
        .any(|site| matches!(site.kind, RateLimitSiteKind::Unresolved)));
}

#[test]
fn note_export_default_records_values_and_identifier_aliases_but_skips_interfaces() {
    let roles = Default::default();
    for (source, has_default, alias) in [
        ("export default function sweep() {}", true, None),
        ("export default class Sweeper {}", true, None),
        ("export default () => {};", true, None),
        ("export default interface SweepShape {}", false, None),
        (
            "function sweep() {}\nexport default sweep;",
            false,
            Some("sweep"),
        ),
    ] {
        let allocator = Allocator::default();
        let parsed = Parser::new(&allocator, source, SourceType::ts()).parse();
        assert!(parsed.diagnostics.is_empty(), "{source}");
        let visitor = extract_queue_facts(
            Path::new("default-export.ts"),
            source,
            &parsed.program,
            &[],
            &roles,
            false,
            None,
        );
        assert_eq!(
            visitor.facts.exported_values.contains("default"),
            has_default,
            "{source}"
        );
        assert_eq!(
            visitor.facts.default_export_alias.as_deref(),
            alias,
            "{source}"
        );
    }
}

#[test]
fn broadcast_publish_and_worker_are_recorded_through_namespace_and_commonjs() {
    let namespace = r#"
import * as glide from "glide-mq";
const events = new glide.Broadcast("events");
events.publish("orders.placed", {});
new glide.BroadcastWorker("events", async (job) => job.data, {
  subscription: "reader",
  subjects: ["orders.*"],
});
"#;
    let commonjs = r#"
const { Broadcast, BroadcastWorker } = require("glide-mq");
const events = new Broadcast("events");
events.publish("orders.placed", {});
new BroadcastWorker("events", async (job) => job.data, {
  subscription: "reader",
  subjects: ["orders.*"],
});
"#;
    let roles = Default::default();
    for (source, source_type) in [
        (namespace, SourceType::mjs()),
        (commonjs, SourceType::cjs()),
    ] {
        let allocator = Allocator::default();
        let parsed = Parser::new(&allocator, source, source_type).parse();
        assert!(parsed.diagnostics.is_empty(), "{source}");
        let semantic = oxc_semantic::SemanticBuilder::new().build(&parsed.program);
        let visitor = extract_queue_facts(
            Path::new("broadcast.js"),
            source,
            &parsed.program,
            &[],
            &roles,
            false,
            Some(semantic.semantic.scoping()),
        );
        assert_eq!(visitor.facts.producers.len(), 1, "{source}");
        assert_eq!(
            visitor.facts.producers[0].job.as_deref(),
            Some("orders.placed"),
            "{source}"
        );
        assert_eq!(visitor.facts.workers.len(), 1, "{source}");
        let worker = &visitor.facts.workers[0];
        assert!(worker.broadcast, "{source}");
        assert_eq!(worker.subjects, ["orders.*"], "{source}");
        assert!(!worker.subjects_unreadable, "{source}");
    }
}

#[test]
fn sender_import_slots_preserve_aliases_and_distinguish_default_imports() {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../test-cases/queue-ast-hop/returned-imports/fixture/caller.ts");
    let source = std::fs::read_to_string(&path).unwrap();
    let allocator = Allocator::default();
    let parsed = Parser::new(&allocator, &source, SourceType::ts()).parse();
    assert!(parsed.diagnostics.is_empty());
    let facts = extract_program_with_scoping(
        &path,
        &source,
        &parsed.program,
        &[],
        &Default::default(),
        false,
        None,
    );
    assert!(!facts.string_imports.contains_key("deliver"));
    for name in ["deliver", "alias", "forward"] {
        assert_eq!(
            facts.named_import_or_reexport(name),
            Some(("./source", "send")),
            "{name}"
        );
    }
    assert_eq!(
        facts.named_import_or_reexport("named"),
        Some(("./source", "default"))
    );
    assert_eq!(facts.named_import_or_reexport("primary"), None);
    assert_eq!(facts.named_import_or_reexport("actions"), None);
}
