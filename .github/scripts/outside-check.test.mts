import assert from "node:assert/strict";
import { execFileSync } from "node:child_process";
import { createHash } from "node:crypto";
import { mkdtempSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { pathToFileURL } from "node:url";
import { compare, download, main, parse, render } from "./outside-check.mts";
import projects from "./outside-projects.json" with { type: "json" };
import { readWorkflow } from "./workflow-contract.mts";

const fixtures = join(import.meta.dirname, "fixtures/outside-check");
const read = (path) => readFileSync(path, "utf8");
const result = (stdout, status = 0) => parse({ stdout, status, stderr: "" });
const before = result(read(join(fixtures, "before.json")));
const after = result(read(join(fixtures, "after.json")));

test("counts duplicate rows, ignoring collection order and object key order", () => {
  assert.deepEqual(compare(before, after), [
    "changed",
    '+1 −1 +files: {"path":"three.ts"} −files: {"path":"two.ts"}',
  ]);
  assert.equal(compare(result('{"rules":[]}'), result('{"warnings":[]}'))[0], "changed");
  assert.deepEqual(compare(before, before), ["same", ""]);
  assert.deepEqual(compare(result("[1]"), result("[]")), ["changed", "+0 −1 −1"]);
  assert.equal(compare(before, { ...before, status: 1 })[0], "changed");
  assert.equal(compare(result("bad"), before)[0], "changed");
});

test("reports command failures separately from findings and identical failures", () => {
  const waiting = parse({
    status: 2,
    stderr: "waiting for lock held by pid 123 for 1s\nerror: bad config",
  });
  assert.equal(compare(result("error: bad config", 2), waiting)[0], "known failure");
  const fail = result("broken", 2);
  assert.deepEqual(compare(fail, fail), ["known failure", "exit 2: broken"]);
  for (const error of [
    parse({ signal: "SIGSEGV" }),
    parse({ error: { code: "ETIMEDOUT" } }),
    result("{"),
    result("null"),
    result('{"error":"internal"}'),
    fail,
  ]) {
    assert.equal(compare(before, error)[0], "problem");
  }
  assert.equal(result('{"rules":[1]}', 1).status, 1);
});

test("renders problems first and keeps untrusted text in one cell and annotation", (t) => {
  const log = t.mock.method(console, "log", () => {});
  const table = render([
    ["same", "", "a/b", "check"],
    ["problem", "x|<y>\n::error::%0A", "a/b", "plan"],
  ]);
  assert.match(table.split("\n")[2], /problem.*a\/b.*plan.*x&#124;&lt;y&gt; ::error::%0A/);
  assert.match(log.mock.calls[0].arguments[0], /^::warning::a\/b plan .*%250A$/);
});

test("outside job stays out of the release gate and runs only on main pushes", () => {
  const { jobs, on } = readWorkflow(join(import.meta.dirname, "../workflows/consumer-check.yml"));
  assert.deepEqual(on.push.branches, ["main"]);
  assert.equal(jobs.outside.if, "github.event_name == 'push'");
  assert.equal(jobs.outside["continue-on-error"], true);
  assert.ok(jobs.outside.steps.every((step) => step["continue-on-error"]));
  assert.ok(!jobs.summary.needs.includes("outside"));
  for (const project of projects) {
    assert.match(project.sha, /^[a-f0-9]{40}$/);
    assert.deepEqual(
      project.commands.slice(0, 4).map((c) => c.split(" ")[0]),
      ["check", "dependents", "impacted-checks", "tests"],
    );
  }
});

test("archives both versions and distinguishes download failures without network access", (t) => {
  const dir = mkdtempSync(join(tmpdir(), "audit-test-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  t.mock.method(console, "log", () => {});
  const previous = process.env.GITHUB_STEP_SUMMARY;
  process.env.GITHUB_STEP_SUMMARY = join(dir, "step.md");
  t.after(() => {
    if (previous === undefined) delete process.env.GITHUB_STEP_SUMMARY;
    else process.env.GITHUB_STEP_SUMMARY = previous;
  });
  const cli = join(fixtures, "cli.sh");
  const asset = {
    name: "no-mistakes-v1-x86_64-unknown-linux-gnu",
    browser_download_url: pathToFileURL(cli).href,
    digest: "sha256:" + createHash("sha256").update(read(cli)).digest("hex"),
  };
  const project = { ...projects[0], repo: "demo/app", commands: ["check"] };
  const fetchFile = (url, path) => {
    if (url.includes("api.github.com"))
      writeFileSync(path, JSON.stringify({ tag_name: "v1", assets: [asset] }));
    else if (url.includes("codeload"))
      execFileSync("tar", ["-czf", path, "-C", join(fixtures, ".."), "outside-check"]);
    else download(url, path);
  };
  const output = join(dir, "reports");
  main([cli, output], [{ ...project, sha: "bad" }, project], fetchFile);
  const summary = read(join(output, "summary.md"));
  assert.match(summary, /unavailable.*project download.*invalid pin/);
  assert.match(summary, /same.*demo\/app/);
  for (const version of ["published", "main"]) {
    assert.equal(
      read(join(output, "demo/app", version + "-0.json")),
      read(join(fixtures, "before.json")),
    );
  }
  asset.digest = "bad";
  main([cli, output], [project], fetchFile);
  assert.match(read(join(output, "summary.md")), /unavailable.*release download.*checksum/);
  assert.throws(() => download(pathToFileURL(join(dir, "missing")).href, join(dir, "file")));
});
