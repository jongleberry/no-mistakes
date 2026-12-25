import assert from "node:assert/strict";
import { execFileSync, spawnSync } from "node:child_process";
import { appendFileSync, cpSync, mkdtempSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { release, runCli, sizeReport, unreleasedPage } from "./release-notes.mts";

const root = join(import.meta.dirname, "../..");
const fixtures = join(import.meta.dirname, "fixtures/release-notes");

// The CI check: it runs with every other script test, for docs-only changes too.
test("every release note entry in the repository is valid", () => {
  assert.doesNotThrow(() => unreleasedPage(root));
});

test("a line added to docs/release-notes.md is named", () => {
  assert.throws(
    () => unreleasedPage(join(fixtures, "appended")),
    /^Error: docs\/release-notes\.md:16: not the pointer text: - A change\.; add a file/u,
  );
});

test("a reference label that two entries define is named", () => {
  assert.throws(
    () => unreleasedPage(join(fixtures, "labels")),
    /^Error: docs\/release-notes\/4-beta\.md: rename \[rule\], which 3-alpha\.md also defines$/u,
  );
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
          "6-open-fence.md",
          "Widget.md",
        ],
      );
      assert.match(message, /6-open-fence\.md: close the code fence/);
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
  const identity = ["-c", "user.name=t", "-c", "user.email=t@example.com"];
  const commit = [...identity, "-c", "commit.gpgsign=false", "commit", "-q"];
  git(...commit, "--allow-empty", "-m", "before the entries");
  git("tag", "--no-sign", "v0.9.0");
  git("add", ".");
  git(...commit, "-m", "release");
  git("tag", "--no-sign", "v1.0.0");
  return dir;
}

test("a release prints the tagged entries and removes only what it released", (t) => {
  const dir = releasedRepository(t);
  const entries = join(dir, "docs/release-notes");
  appendFileSync(join(entries, "9-gadget-aliases.md"), "More since the release.\n");
  cpSync(join(entries, "7-widget-exit-code.md"), join(entries, "20-later.md"));
  rmSync(join(entries, "12-gadget-baseline.md"));

  const file = join(dir, "notes.md");
  const { out: report, err } = runCli(["release", "v1.0.0", file], dir);
  const out = readFileSync(file, "utf8");

  assert.equal(report, `wrote ${file}: ${out.length} characters\n`);
  assert.match(out, /^# Changes in v1\.0\.0\n\n## Breaking\n/);
  const blob = "https://github.com/jongleberry/no-mistakes/blob/v1.0.0";
  assert.ok(out.includes(`(${blob}/docs/rules/widget-check.md)`), out);
  assert.ok(out.includes(`[steps]: ${blob}/docs/rules/gadget-limit.md#upgrading`), out);
  assert.equal(out.match(/widget-check` exits 1/g).length, 1, "the later entry is not released");
  assert.equal(err, "kept docs/release-notes/9-gadget-aliases.md: it changed after v1.0.0\n");
  assert.deepEqual(readdirSync(entries).sort(), [".keep", "20-later.md", "9-gadget-aliases.md"]);
});

test("a release needs a tag, so it cannot remove unreleased entries", (t) => {
  const dir = releasedRepository(t);
  const file = join(dir, "notes.md");
  assert.throws(() => release(dir, "HEAD", file));
  assert.throws(() => release(dir, "v0.9.0", file), /v0\.9\.0 holds no entry files/);
  assert.equal(readdirSync(join(dir, "docs/release-notes")).length, 5);
});

test("notes that cannot be written leave every entry in place", (t) => {
  const dir = releasedRepository(t);
  assert.throws(() => release(dir, "v1.0.0", join(dir, "missing/notes.md")), /ENOENT/);
  assert.equal(readdirSync(join(dir, "docs/release-notes")).length, 5);
});

test("notes over the size of a release text are called out", () => {
  assert.equal(sizeReport("n.md", "x".repeat(125_000)), "wrote n.md: 125000 characters\n");
  assert.match(sizeReport("n.md", "x".repeat(125_001)), /over the 125000 .*attach the file/);
});

test("the command line prints the page and refuses other arguments", () => {
  assert.equal(runCli(["page"], join(fixtures, "absent")).out, "# Unreleased changes\n");
  assert.throws(() => runCli(["release", "v1.0.0"], root), /usage:/);
  const script = join(import.meta.dirname, "release-notes.mts");
  const run = (...args) => spawnSync(process.execPath, [script, ...args], { encoding: "utf8" });
  assert.equal(run("page").status, 0);
  const refused = run("publish");
  assert.equal(refused.status, 1);
  assert.match(refused.stderr, /usage:/);
});
