import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { appendFileSync, cpSync, mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { release, runCli, unreleasedPage } from "./release-notes.mts";

const root = join(import.meta.dirname, "../..");
const fixtures = join(import.meta.dirname, "fixtures/release-notes");

// The CI check: it runs with every other script test, for docs-only changes too.
test("every release note entry in the repository is valid", () => {
  assert.doesNotThrow(() => unreleasedPage(root));
});

test("docs/release-notes.md holds no entries of its own", () => {
  const page = readFileSync(join(root, "docs/release-notes.md"), "utf8");
  assert.doesNotMatch(page, /^##/mu, "add a file under docs/release-notes/ instead");
});

test("the page groups entries by section, untitled first, in issue order, with links", () => {
  assert.equal(
    unreleasedPage(join(fixtures, "valid")),
    readFileSync(join(fixtures, "page.md"), "utf8"),
  );
  assert.equal(unreleasedPage(join(fixtures, "absent")), "# Unreleased changes\n");
});

test("every invalid entry is named with its fix", () => {
  assert.throws(
    () => unreleasedPage(join(fixtures, "invalid")),
    ({ message }) => {
      const lines = message.split("\n").map((line) => line.replace("docs/release-notes/", ""));
      assert.deepEqual(
        lines.map((line) => line.split(":")[0]),
        [
          "1-no-front-matter.md",
          "2-unknown-section.md",
          "3-no-section.md",
          "4-empty.md",
          "5-own-heading.md",
          "Widget.md",
        ],
      );
      assert.match(message, /one of: breaking, checks, options, comments, test-plans, migration/);
      return true;
    },
  );
});

test("a link that cannot be rewritten is an error", () => {
  assert.throws(() => unreleasedPage(join(fixtures, "escaped")), /without escapes/);
});

function releasedRepository(t) {
  const dir = mkdtempSync(join(tmpdir(), "release-notes-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  cpSync(join(fixtures, "valid"), dir, { recursive: true });
  const git = (...args) => execFileSync("git", args, { cwd: dir });
  git("init", "-q");
  git("add", ".");
  const identity = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
  git(...identity, "-c", "commit.gpgsign=false", "commit", "-qm", "release");
  git("tag", "--no-sign", "v1.0.0");
  return dir;
}

test("a release prints the tagged entries and removes only what it released", (t) => {
  const dir = releasedRepository(t);
  const entries = join(dir, "docs/release-notes");
  appendFileSync(join(entries, "9-gadget-aliases.md"), "More since the release.\n");
  cpSync(join(entries, "7-widget-exit-code.md"), join(entries, "20-later.md"));
  rmSync(join(entries, "12-gadget-baseline.md"));

  const { out, err } = runCli(["release", "v1.0.0"], dir);

  assert.match(out, /^# Changes in v1\.0\.0\n\n## Breaking\n/);
  const blob = "https://github.com/jongleberry/no-mistakes/blob/v1.0.0";
  assert.ok(out.includes(`(${blob}/docs/rules/widget-check.md)`), out);
  assert.ok(out.includes(`[steps]: ${blob}/docs/rules/gadget-limit.md#upgrading`), out);
  assert.equal(out.match(/widget-check` exits 1/g).length, 1, "the later entry is not released");
  assert.equal(err, "kept docs/release-notes/9-gadget-aliases.md: it changed after v1.0.0\n");
  assert.deepEqual(readdirSync(entries).sort(), ["20-later.md", "9-gadget-aliases.md"]);
});

test("a release needs a tag, so it cannot remove unreleased entries", (t) => {
  const dir = releasedRepository(t);
  assert.throws(() => release(dir, "HEAD"));
  assert.equal(readdirSync(join(dir, "docs/release-notes")).length, 4);
});

test("the command line prints the page and refuses other arguments", () => {
  assert.equal(runCli(["page"], join(fixtures, "absent")).out, "# Unreleased changes\n");
  assert.throws(() => runCli(["release"], root), /usage:/);
  const script = join(import.meta.dirname, "release-notes.mts");
  const run = (...args) => spawnSync(process.execPath, [script, ...args], { encoding: "utf8" });
  assert.equal(run("page").status, 0);
  const refused = run("publish");
  assert.equal(refused.status, 1);
  assert.match(refused.stderr, /usage:/);
});
