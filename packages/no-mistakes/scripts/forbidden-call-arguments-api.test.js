const assert = require("node:assert/strict");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");

test(
  "compiled argument predicates share async CLI-equivalent CJS/ESM/prepared checks",
  { skip: !compiled },
  async () => {
    const cjs = require("../index.js");
    const esm = await import("../index.mjs");
    const root = join(
      __dirname,
      "../../../test-cases/rules/forbidden-calls/argument-predicates/fixture",
    );
    const options = { root, config: join(root, ".no-mistakes.yml") };
    const pending = cjs.check(options);
    assert.ok(pending instanceof Promise);
    const report = await pending;
    assert.deepEqual(await esm.check(options), report);
    assert.deepEqual(
      report.rules.map((finding) => [finding.file, finding.line, finding.target]),
      [
        ["repro.mjs", 14, "module export `node:child_process#execFile`"],
        ["repro.mjs", 15, "module export `node:child_process#execFile`"],
      ],
    );
    assert.ok(
      report.rules.every((finding) => finding.message.includes("no-live-analyzer-from-tests")),
    );
    const aggregate = await cjs.analyzeProject({ ...options, reports: [{ type: "check" }] });
    assert.deepEqual(aggregate.reports[0].result, report);
  },
);

test(
  "compiled forbidden calls match Rust call identity and traversal",
  { skip: !compiled },
  async () => {
    const cjs = require("../index.js");
    const root = join(
      __dirname,
      "../../../test-cases/rules/forbidden-calls/rust-call-identity/fixture",
    );
    const check = (name) => cjs.check({ root, config: join(root, "configs", `${name}.yml`) });

    const directPending = check("direct");
    assert.ok(directPending instanceof Promise);
    const direct = await directPending;
    const prepared = await cjs.analyzeProject({
      root,
      config: join(root, "configs", "direct.yml"),
      reports: [{ type: "check" }],
    });
    assert.deepEqual(prepared.reports[0].result, direct);
    assert.deepEqual(
      direct.rules.map(({ file, line, target }) => [file, line, target]),
      [["src/lib.rs", 6, "repository function `src/forbidden.rs#forbidden`"]],
    );

    const transitive = await check("transitive");
    assert.deepEqual(
      transitive.rules.map(({ file, line, target }) => [file, line, target]),
      [
        ["src/helpers.rs", 4, "repository function `src/forbidden.rs#forbidden`"],
        ["src/lib.rs", 6, "repository function `src/forbidden.rs#forbidden`"],
      ],
    );
    assert.equal((await check("suppressed")).rules.length, 0);
    const unknown = await check("unknown");
    assert.deepEqual(unknown.rules, []);
    assert.deepEqual(
      unknown.advisories.map(({ file, line }) => [file, line]),
      [["src/lib.rs", 16]],
    );
    assert.match(unknown.advisories[0].target, /^unknown call \(.+\)$/);
    assert.equal((await check("same-name")).rules.length, 0);
    const mixed = await check("mixed");
    assert.deepEqual(
      mixed.rules.map(({ file, line }) => [file, line]),
      [
        ["src/lib.rs", 6],
        ["src/timer.ts", 2],
      ],
    );
    assert.deepEqual(
      mixed.advisories.map(({ file, line }) => [file, line]),
      [["src/timer.ts", 6]],
    );
    const syntax = await check("syntax");
    assert.deepEqual(syntax.rules, []);
    assert.match(syntax.advisories[0].target, /^unknown Rust syntax/);
    assert.deepEqual(
      syntax.advisories.map(({ line }) => line).sort((a, b) => a - b),
      [2, 10],
    );
    assert.match(
      (await check("missing")).incomplete[0].message,
      /cannot resolve Rust function root/,
    );
    assert.match((await check("outside")).incomplete[0].message, /outside tests.rust.packages/);
    await assert.rejects(check("spelling"), /Rust requires function targets/);
  },
);
