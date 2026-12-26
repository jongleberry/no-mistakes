use super::{Location, Shape, SourceDemand};
use oxc_allocator::Allocator;
use std::path::Path;

fn collect_demand(source: &str, filename: &str, demand: SourceDemand) -> Vec<Location> {
    let path = Path::new(filename);
    let allocator = Allocator::default();
    let source_type = no_mistakes_ts_facts::ast::source_type(path).expect("source type");
    let parsed = no_mistakes_ts_facts::ast::parse(path, &allocator, source, source_type);
    let built = oxc_semantic::SemanticBuilder::new()
        .with_build_nodes(true)
        .build(&parsed.program);
    super::collect(demand, source, &parsed.program, &built.semantic)
}

#[test]
fn commonjs_export_alias_mutations_do_not_report_stale_retries() {
    let pw = SourceDemand {
        playwright_tests: true,
        ..Default::default()
    };
    let vt_cfg = SourceDemand {
        vitest_config: true,
        ..Default::default()
    };
    let flags = |src: &str, path: &str, demand: SourceDemand| {
        let locs = collect_demand(src, path, demand);
        (
            locs.iter()
                .any(|l| matches!(l.shape, Shape::Retry(_, Some(2)))),
            locs.iter()
                .any(|l| matches!(l.shape, Shape::UnreadRetry(..))),
        )
    };
    let cases = [
        (
            "import { test } from \"@playwright/test\"; const opts = { retries: 2 }; module.exports = opts; module.exports.retries = 0; test.describe.configure(opts);",
            "spec.ts",
            pw,
            (false, true),
        ),
        (
            "import { test } from \"@playwright/test\"; const opts = { retries: 2 }; exports = opts; exports.retries = 0; test.describe.configure(opts);",
            "spec.ts",
            pw,
            (false, true),
        ),
        (
            "import { test } from \"@playwright/test\"; const opts = { retries: 2 }; exports.opts = opts; exports.opts.retries = 0; test.describe.configure(opts);",
            "spec.ts",
            pw,
            (false, true),
        ),
        (
            "import { test } from \"@playwright/test\"; const opts = { retries: 2 }; module.exports = opts; const a = module.exports; a.retries = 0; test.describe.configure(opts);",
            "spec.ts",
            pw,
            (false, true),
        ),
        (
            "import { test } from \"@playwright/test\"; const opts = { retries: 2 }; module.exports = opts; Object.assign(module.exports, { retries: 0 }); test.describe.configure(opts);",
            "spec.ts",
            pw,
            (false, true),
        ),
        (
            "import { test } from \"@playwright/test\"; const opts = { retries: 2 }; module.exports = { opts }; module.exports.opts.retries = 0; test.describe.configure(opts);",
            "spec.ts",
            pw,
            (false, true),
        ),
        (
            "import { test } from \"@playwright/test\"; const opts = { retries: 2 }; (module.exports = opts).retries = 0; test.describe.configure(opts);",
            "spec.ts",
            pw,
            (false, true),
        ),
        (
            "import { test } from \"@playwright/test\"; const opts = { retries: 2 }; let alias: any; (alias = opts).retries = 0; test.describe.configure(opts);",
            "spec.ts",
            pw,
            (false, true),
        ),
        (
            "const cfg = { test: { retry: 2 } }; module.exports = () => cfg; module.exports().test.retry = 0;",
            "vitest.config.cjs",
            vt_cfg,
            (false, true),
        ),
        (
            "import { test } from \"@playwright/test\"; const opts = { retries: 2 }; module.exports = opts; test.describe.configure(opts);",
            "spec.ts",
            pw,
            (true, false),
        ),
        (
            "import { test } from \"@playwright/test\"; const opts = { retries: 2 }; module[\"exports\"] = opts; test.describe.configure(opts);",
            "spec.ts",
            pw,
            (true, false),
        ),
        (
            "import { test } from \"@playwright/test\"; const opts = { retries: 2 }; exports = opts; test.describe.configure(opts);",
            "spec.ts",
            pw,
            (true, false),
        ),
        (
            "const cfg = { test: { retry: 2 } }; module.exports = () => cfg;",
            "vitest.config.cjs",
            vt_cfg,
            (true, false),
        ),
    ];
    for (src, path, demand, want) in cases {
        assert_eq!(flags(src, path, demand), want, "{src}");
    }
}

#[test]
fn unproven_member_calls_and_commonjs_escapes_do_not_report_stale_retries() {
    let pw = SourceDemand {
        playwright_tests: true,
        ..Default::default()
    };
    let cjs_pw = SourceDemand {
        playwright_config: true,
        ..Default::default()
    };
    let flags = |src: &str, path: &str, demand: SourceDemand| {
        let locs = collect_demand(src, path, demand);
        (
            locs.iter()
                .any(|l| matches!(l.shape, Shape::Retry(_, Some(2)))),
            locs.iter()
                .any(|l| matches!(l.shape, Shape::UnreadRetry(..))),
        )
    };
    let cases = [
        ("import { test } from \"@playwright/test\"; const opts = { retries: 2, includes() { this.retries = 0; } }; opts.includes(); test.describe.configure(opts);", "spec.ts", pw, (false, true)),
        ("import { test } from \"@playwright/test\"; const opts = { retries: 2, push() { this.retries = 0; } }; opts.push(); test.describe.configure(opts);", "spec.ts", pw, (false, true)),
        ("import { test } from \"@playwright/test\"; const opts = { retries: 2, hasOwnProperty() { this.retries = 0; } }; opts.hasOwnProperty(); test.describe.configure(opts);", "spec.ts", pw, (false, true)),
        ("module.exports = { retries: 2 }; let alias; alias = module.exports; alias.retries = 0;", "playwright.config.cjs", cjs_pw, (false, true)),
        ("module.exports = { retries: 2 }; let alias; (alias = module.exports).retries = 0;", "playwright.config.cjs", cjs_pw, (false, true)),
        ("(module.exports = { retries: 2 }).retries = 0;", "playwright.config.cjs", cjs_pw, (false, true)),
        ("module.exports = { retries: 2 }; function get() { return module.exports; } get().retries = 0;", "playwright.config.cjs", cjs_pw, (false, true)),
        ("module.exports = { retries: 2 }; const get = () => module.exports; get().retries = 0;", "playwright.config.cjs", cjs_pw, (false, true)),
        ("module.exports = { retries: 2 }; try { throw module.exports; } catch (e) { e.retries = 0; }", "playwright.config.cjs", cjs_pw, (false, true)),
        ("module.exports = { retries: 2 }; for (const x of [module.exports]) { x.retries = 0; }", "playwright.config.cjs", cjs_pw, (false, true)),
        ("module.exports = { retries: 2, includes() { this.retries = 0; } }; module.exports.includes();", "playwright.config.cjs", cjs_pw, (false, true)),
        ("module.exports = { retries: 2, push() { this.retries = 0; } }; module.exports.push();", "playwright.config.cjs", cjs_pw, (false, true)),
        ("module.exports = { retries: 2 }; const m = module; m.exports.retries = 0;", "playwright.config.cjs", cjs_pw, (false, true)),
        ("module.exports = { retries: 2 }; const alias = module.exports; console.log(alias.retries);", "playwright.config.cjs", cjs_pw, (true, false)),
        ("module.exports = { retries: 2 }; if (module.exports) console.log(module.exports.retries);", "playwright.config.cjs", cjs_pw, (true, false)),
    ];
    for (src, path, demand, want) in cases {
        assert_eq!(flags(src, path, demand), want, "{src}");
    }
}
