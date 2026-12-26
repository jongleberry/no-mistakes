const assert = require("node:assert/strict");
const { join } = require("node:path");
const test = globalThis.test || require("node:test").test;
const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");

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
    await assert.rejects(check("spelling"), /Rust requires function targets/);
  },
);
