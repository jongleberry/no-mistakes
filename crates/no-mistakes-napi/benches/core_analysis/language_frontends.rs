use super::shard;
use criterion::{black_box, Criterion, Throughput};
use no_mistakes::benchmark_support::{
    collect_dotnet_frontend_facts, collect_language_frontend_edges,
    collect_language_frontend_facts, collect_swift_frontend_facts, language_frontend_fixture,
    match_language_frontend_queue_globs, native_frontend_fixture, LanguageFrontendSummary,
    NativeFrontendSummary,
};

pub(super) fn bench_language_frontends(c: &mut Criterion) {
    // Keep this wrapper stable: criterion_group includes its name in CodSpeed
    // identities. The shard gates only isolate setup and measurement work.
    if shard::should_run(shard::LANGUAGE_FRONTENDS) {
        if super::frontend_lifecycle::selected() {
            super::frontend_lifecycle::register(c);
        } else {
            register_language_frontends(c);
        }
    }

    if shard::should_run(shard::NATIVE_FRONTENDS) {
        register_native_frontends(c);
    }
}

fn register_language_frontends(c: &mut Criterion) {
    let fixture = language_frontend_fixture();
    let facts = collect_language_frontend_facts(&fixture);
    let edges = collect_language_frontend_edges(&fixture);
    let globs = match_language_frontend_queue_globs(&fixture);
    let expected = LanguageFrontendSummary::expected();
    assert_eq!(
        facts,
        expected.facts_only(),
        "language-frontend extract preflight drifted: {facts:?}"
    );
    assert_eq!(
        edges,
        expected.edges_only(),
        "language-frontend edge preflight drifted: {edges:?}"
    );
    assert_eq!(
        globs,
        expected.globs_only(),
        "language-frontend glob preflight drifted: {globs:?}"
    );

    let mut group = c.benchmark_group("language_frontends");
    group.throughput(Throughput::Elements(expected.files as u64));
    group.bench_function("extract", |b| {
        b.iter(|| black_box(collect_language_frontend_facts(black_box(&fixture))));
    });
    group.bench_function("edges", |b| {
        b.iter(|| black_box(collect_language_frontend_edges(black_box(&fixture))));
    });
    group.bench_function("queue_glob_match", |b| {
        b.iter(|| black_box(match_language_frontend_queue_globs(black_box(&fixture))));
    });
    group.finish();
}

fn register_native_frontends(c: &mut Criterion) {
    let native_fixture = native_frontend_fixture();
    let swift = collect_swift_frontend_facts(&native_fixture);
    let dotnet = collect_dotnet_frontend_facts(&native_fixture);
    assert_eq!(
        swift,
        NativeFrontendSummary {
            files: 15,
            parsed_files: 5,
            physical_reads: 7,
        },
        "update the stable Swift benchmark preflight after intentional fixture changes"
    );
    assert_eq!(
        dotnet,
        NativeFrontendSummary {
            files: 12,
            parsed_files: 5,
            physical_reads: 7,
        },
        "update the stable .NET benchmark preflight after intentional fixture changes"
    );

    let mut native_group = c.benchmark_group("native_frontends");
    native_group.bench_function("swift_facts", |b| {
        b.iter(|| black_box(collect_swift_frontend_facts(black_box(&native_fixture))));
    });
    native_group.bench_function("dotnet_facts", |b| {
        b.iter(|| black_box(collect_dotnet_frontend_facts(black_box(&native_fixture))));
    });
    native_group.finish();
}
