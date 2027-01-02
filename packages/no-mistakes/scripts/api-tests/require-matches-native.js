const { assert, test, readFileSync, join, repositoryRoot } = require("./context");
const compiled = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");
const input = (name) =>
  JSON.parse(
    readFileSync(join(repositoryRoot, "fixtures/napi/postgres-require-matches", name), "utf8"),
  );

test(
  "requireMatches distinguishes protected, absent, violating and incomplete reads",
  { skip: !compiled },
  async () => {
    const request = input("matches.json");
    const cjs = require("../../index.js");
    const esm = await import("../../index.mjs");
    const pending = cjs.postgresRequireMatches(request);
    assert.equal(typeof pending.then, "function");
    const reports = await pending;
    assert.deepEqual(await esm.postgresRequireMatches(request), reports);
    assert.deepEqual(
      reports.map((r) => r.fileName),
      request.inputs.map((i) => i.fileName),
    );
    assert.deepEqual(
      reports.map(({ status, protectedReads, matchedReads, incompleteReasons, violations }) => [
        status,
        protectedReads,
        matchedReads,
        incompleteReasons,
        violations,
      ]),
      [
        ["valid", 1, 1, [], []],
        ["noProtectedReads", 0, 0, [], []],
        ["violation", 1, 0, [], [{ line: 1, check: "match:posts.id=eligibility.post_id" }]],
        ["incomplete", 1, 0, ["unproven-match"], []],
      ],
    );
    const more = await cjs.postgresRequireMatches({ ...request, inputs: input("more.json") });
    assert.deepEqual(
      more.map((r) => [r.status, r.matchedReads, r.incompleteReasons]),
      [
        ["valid", 2, []],
        ["violation", 0, []],
        ["violation", 0, []],
        ["noProtectedReads", 0, []],
        ["violation", 0, ["parse-error"]],
        ["incomplete", 0, ["parse-error"]],
        ["incomplete", 0, ["incomplete-query"]],
        ["incomplete", 0, ["no-statement"]],
      ],
    );
    const statementsRequest = { ...request, inputs: input("statements.json") };
    const statements = await cjs.postgresRequireMatches(statementsRequest);
    assert.deepEqual(await esm.postgresRequireMatches(statementsRequest), statements);
    const byName = new Map(statements.map((r) => [r.fileName, r]));
    assert.equal(statements.length, 43);
    assert.deepEqual(
      statements.map((r) => [
        r.fileName,
        r.status,
        r.protectedReads,
        r.matchedReads,
        r.incompleteReasons,
      ]),
      [
        ["set-local", "noProtectedReads", 0, 0, []],
        ["set-constraints", "noProtectedReads", 0, 0, []],
        ["select-then-copy-table", "incomplete", 0, 0, ["incomplete-query"]],
        ["copy-table-alone", "incomplete", 0, 0, ["incomplete-query"]],
        ["copy-from", "noProtectedReads", 0, 0, []],
        ["copy-query-valid", "valid", 1, 1, []],
        ["execute-alone", "incomplete", 0, 0, ["incomplete-query"]],
        ["call-alone", "incomplete", 0, 0, ["incomplete-query"]],
        ["explain-plan-only", "noProtectedReads", 0, 0, []],
        ["explain-analyze-violation", "violation", 1, 0, []],
        ["explain-analyse-violation", "violation", 1, 0, []],
        ["explain-analyze-valid", "valid", 1, 1, []],
        ["explain-unknown-option", "incomplete", 0, 0, ["incomplete-query"]],
        ["explain-analyze-execute", "incomplete", 0, 0, ["incomplete-query"]],
        ["do-empty", "incomplete", 0, 0, ["incomplete-query"]],
        ["do-perform-read", "incomplete", 0, 0, ["parse-error"]],
        ["valid-before-copy", "incomplete", 1, 1, ["incomplete-query"]],
        ["copy-before-valid", "incomplete", 1, 1, ["incomplete-query"]],
        ["valid-before-execute", "incomplete", 1, 1, ["incomplete-query"]],
        ["execute-before-valid", "incomplete", 1, 1, ["incomplete-query"]],
        ["valid-before-call", "incomplete", 1, 1, ["incomplete-query"]],
        ["call-before-valid", "incomplete", 1, 1, ["incomplete-query"]],
        ["valid-before-do", "incomplete", 1, 1, ["incomplete-query"]],
        ["do-before-valid", "incomplete", 1, 1, ["incomplete-query"]],
        ["violation-before-copy", "violation", 1, 0, ["incomplete-query"]],
        ["set-before-valid", "valid", 1, 1, []],
        ["comment-only", "incomplete", 0, 0, ["no-statement"]],
        ["explain-analyse-unparenthesized-violation", "violation", 1, 0, []],
        ["explain-analyse-mixed-case-multiline-violation", "violation", 1, 0, []],
        ["explain-analyse-true-violation", "violation", 1, 0, []],
        ["explain-analyse-on-violation", "violation", 1, 0, []],
        ["explain-analyse-one-violation", "violation", 1, 0, []],
        ["explain-analyze-on-violation", "violation", 1, 0, []],
        ["explain-analyze-one-violation", "violation", 1, 0, []],
        ["explain-analyse-false-plan-only", "noProtectedReads", 0, 0, []],
        ["explain-analyse-off-plan-only", "noProtectedReads", 0, 0, []],
        ["explain-analyse-zero-plan-only", "noProtectedReads", 0, 0, []],
        ["explain-analyze-false-plan-only", "noProtectedReads", 0, 0, []],
        ["explain-analyze-off-plan-only", "noProtectedReads", 0, 0, []],
        ["explain-analyze-zero-plan-only", "noProtectedReads", 0, 0, []],
        ["explain-analyse-valid", "valid", 1, 1, []],
        ["explain-analyze-unlisted-option", "incomplete", 0, 0, ["incomplete-query"]],
        ["explain-analyse-unlisted-option", "incomplete", 0, 0, ["incomplete-query"]],
      ],
    );
    assert.deepEqual(byName.get("explain-analyse-mixed-case-multiline-violation").violations, [
      { line: 6, check: "match:posts.id=eligibility.post_id" },
    ]);
    assert.deepEqual(byName.get("violation-before-copy").violations, [
      { line: 1, check: "match:posts.id=eligibility.post_id" },
    ]);
    const pair = request.requireMatches[0];
    const [both] = await cjs.postgresRequireMatches({
      inputs: request.inputs.slice(0, 1),
      requireMatches: [pair, { ...pair, column: "another_id" }],
    });
    assert.deepEqual([both.status, both.protectedReads, both.matchedReads], ["violation", 1, 0]);
    await assert.rejects(
      cjs.postgresRequireMatches({ ...request, requireMatches: [] }),
      /at least one key pair/,
    );
    await assert.rejects(
      cjs.postgresRequireMatches({ ...request, requireMatches: [{ ...pair, column: "a.b" }] }),
      /requireMatches.column/,
    );
    await assert.rejects(
      cjs.postgresRequireMatches({ ...request, inputs: [{ fileName: " ", sql: "" }] }),
      /fileName/,
    );
  },
);
