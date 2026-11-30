const assert = require("node:assert/strict");
const { readFileSync } = require("node:fs");
const path = require("node:path");
const { test } = require("node:test");
const { parse } = require("yaml");

const workflow = parse(readFileSync(path.join(__dirname, "../workflows/ci.yml"), "utf8"));

test("every release-asset download in ci.yml retries transient errors and verifies a checksum", () => {
  let downloads = 0;
  for (const [jobId, job] of Object.entries(workflow.jobs)) {
    for (const step of job.steps ?? []) {
      for (const line of String(step.run ?? "").split("\n")) {
        if (!/curl\b.*github\.com\/[^ ]*\/releases\/download\//.test(line)) continue;
        downloads += 1;
        const where = `${jobId}: ${step.name}`;
        assert.match(line, /--retry \d+/, `${where} must pass --retry`);
        assert.match(line, /--retry-all-errors/, `${where} must retry HTTP errors`);
        assert.match(line, /--connect-timeout \d+/, `${where} must bound connect time`);
        assert.match(step.run, /sha256sum -c/, `${where} must verify a checksum`);
        assert.ok(step["timeout-minutes"] <= 5, `${where} must keep its step timeout`);
      }
    }
  }
  assert.ok(downloads >= 1, "expected at least one release download");
});
