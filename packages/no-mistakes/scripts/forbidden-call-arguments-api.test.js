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

test("compiled C# forbidden calls use project identities", { skip: !compiled }, async () => {
  const api = require("../index.js");
  const root = join(
    __dirname,
    "../../../test-cases/rules/forbidden-calls/csharp-call-identity/fixture",
  );
  const options = (name) => {
    const dir = name === "suppressed" ? join(root, "..", name) : root;
    return { root: dir, config: join(dir, "configs", `${name}.yml`) };
  };
  const check = (name) => api.check(options(name));
  const pending = check("direct");
  assert.ok(pending instanceof Promise);
  const direct = await pending;
  const prepared = await api.analyzeProject({ ...options("direct"), reports: [{ type: "check" }] });
  assert.deepEqual(prepared.reports[0].result, direct);
  const sites = (result) => result.rules.map(({ file, line, target }) => [file, line, target]);
  const mark = "repository function `Ledger/Stamp.cs#Ledger.Stamp.Mark(int)`";
  assert.deepEqual(sites(direct), [["Desk/Entry.cs", 10, mark]]);
  assert.deepEqual(
    (await check("mixed")).rules.map(({ file }) => file),
    ["Desk/Entry.cs", "clock.ts"],
  );
  assert.deepEqual(sites(await check("transitive")), [
    ["Desk/Entry.cs", 10, mark],
    ["Ledger/Stamp.cs", 8, mark],
  ]);
  assert.deepEqual(sites(await check("construct")), [
    ["Desk/Entry.cs", 17, "repository function `Ledger/Stamp.cs#Ledger.Stamp..ctor`"],
  ]);
  for (const name of ["same-name", "suppressed", "ignore", "disabled"]) {
    const result = await check(name);
    assert.deepEqual(result.rules, []);
    assert.deepEqual(result.advisories, []);
  }
  const unknown = await check("unknown");
  assert.deepEqual(unknown.rules, []);
  assert.deepEqual(
    unknown.advisories.map(({ line }) => line),
    [16],
  );
  assert.match(unknown.advisories[0].target, /^unknown call \(C# /);
  assert.match((await check("syntax")).advisories[0].target, /^unknown C# syntax/);
  assert.deepEqual(sites(await check("this")), [
    ["Desk/Chain.cs", 6, "repository function `Desk/Chain.cs#Desk.Chain..ctor(int)`"],
  ]);
  assert.deepEqual(sites(await check("base")), [
    ["Desk/Chain.cs", 7, "repository function `Ledger/Stamp.cs#Ledger.Stamp..ctor`"],
  ]);
  const branches = await check("branches");
  assert.deepEqual(sites(branches), [["Desk/Chain.cs", 14, mark]]);
  assert.deepEqual(
    branches.advisories.map(({ line }) => line),
    [19],
  );
  const unrelated = await check("unrelated");
  assert.deepEqual(sites(unrelated), sites(direct));
  assert.deepEqual(
    unrelated.incomplete.map(({ consumer }) => consumer),
    ["dotnet"],
  );
  assert.match((await check("missing")).incomplete[0].message, /cannot resolve C# function root/);
  assert.match((await check("outside")).incomplete[0].message, /outside configured/);
  await assert.rejects(check("spelling"), /C# requires function targets/);
});

test("compiled Swift forbidden calls use package identities", { skip: !compiled }, async () => {
  const api = require("../index.js");
  const root = join(
    __dirname,
    "../../../test-cases/rules/forbidden-calls/swift-call-identity/fixture",
  );
  const options = (name) => {
    const dir = name === "suppressed" ? join(root, "..", name) : root;
    return { root: dir, config: join(dir, "configs", `${name}.yml`) };
  };
  const check = (name) => api.check(options(name));
  const pending = check("direct");
  assert.ok(pending instanceof Promise);
  const direct = await pending;
  const prepared = await api.analyzeProject({ ...options("direct"), reports: [{ type: "check" }] });
  assert.deepEqual(prepared.reports[0].result, direct);

  const sites = (result) => result.rules.map(({ file, line, target }) => [file, line, target]);
  const entry = "Mail/Sources/Desk/Entry.swift";
  const send = "repository function `Mail/Sources/Delivery/Mailer.swift#Mailer.send(to:)`";
  assert.deepEqual(sites(direct), [[entry, 8, send]]);
  assert.deepEqual(direct.advisories, []);
  assert.deepEqual(sites(await check("transitive")), [
    ["Mail/Sources/Delivery/Forward.swift", 3, send],
    [entry, 8, send],
  ]);
  assert.deepEqual(sites(await check("construct")), [
    [entry, 20, "repository function `Mail/Sources/Delivery/Mailer.swift#Mailer.init`"],
  ]);
  for (const name of [
    "same-name",
    "suppressed",
    "calls-only",
    "ignore",
    "disabled",
    "unanalyzable-ignore",
    "syntax-ignore",
    // Entry.swift has no top-level calls; module roots exclude function bodies.
    "module-root",
  ]) {
    const result = await check(name);
    assert.deepEqual(result.rules, []);
    assert.deepEqual(result.advisories, []);
  }
  assert.deepEqual(sites(await check("ts-only")), [["clock.ts", 1, "global `setTimeout`"]]);
  assert.deepEqual(sites(await check("mixed-glob")), [
    [entry, 8, send],
    ["clock.ts", 1, "global `setTimeout`"],
  ]);

  const unknown = await check("unknown");
  assert.deepEqual(unknown.rules, []);
  assert.deepEqual(
    unknown.advisories.map(({ line }) => line),
    [10, 11, 12],
  );
  for (const finding of unknown.advisories) {
    assert.match(finding.target, /^unknown call \(Swift /);
  }
  assert.match((await check("syntax")).advisories[0].target, /^unknown Swift syntax/);
  assert.match(
    (await check("missing")).incomplete[0].message,
    /cannot resolve Swift function root/,
  );
  await assert.rejects(check("spelling"), /Swift requires function targets/);
});
