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
