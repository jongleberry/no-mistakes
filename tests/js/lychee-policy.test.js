const assert = require("node:assert/strict");
const { execFileSync } = require("node:child_process");
const { readFileSync } = require("node:fs");
const { join } = require("node:path");

const repoRoot = join(__dirname, "../..");
const fixture = JSON.parse(
  readFileSync(
    join(repoRoot, "test-cases/rust-validation/fixture/lychee-codspeed-challenge.json"),
    "utf8",
  ),
);

test("Lychee ignores only the CodSpeed profile blocked by Vercel", () => {
  const ignoredPatterns = readFileSync(join(repoRoot, ".lycheeignore"), "utf8")
    .split(/\r?\n/)
    .map((line) => line.trim())
    .filter((line) => line && !line.startsWith("#"));
  const matchingPatterns = ignoredPatterns.filter((pattern) =>
    new RegExp(pattern).test(fixture.exactChallengeUrl),
  );

  assert.equal(matchingPatterns.length, 1);
  assert.equal(
    matchingPatterns[0],
    "^https://app[.]codspeed[.]io/jonathanong/no-mistakes[?]utm_source=badge$",
  );
  for (const url of fixture.mustRemainChecked) {
    assert.equal(
      ignoredPatterns.some((pattern) => new RegExp(pattern).test(url)),
      false,
      `${url} must remain under link checking`,
    );
  }

  const workflow = readFileSync(join(repoRoot, ".github/workflows/ci.yml"), "utf8");
  assert.doesNotMatch(workflow, /--accept[^\n]*(?:429|4xx)/);
});

// checksums.json locks these bytes, and ci.yml excludes them from Lychee.
const HASH_LOCKED_NOTES = new Set([
  "docs/performance/2238/39488578982/README.md",
  "docs/performance/2238/39488578982/tables.md",
]);
const ACTIONS_RUN_LINK = /https?:\/\/github\.com\/[\w.-]+\/no-mistakes\/(?:actions\/)?runs\/\d/u;

test("Markdown cites pull requests, not Actions run pages", () => {
  const files = execFileSync("git", ["ls-files", "-z", "--", "*.md", "*.mdx"], {
    cwd: repoRoot,
    encoding: "utf8",
  })
    .split("\0")
    .filter(Boolean);
  const offenders = files.filter(
    (file) =>
      !HASH_LOCKED_NOTES.has(file) &&
      ACTIONS_RUN_LINK.test(readFileSync(join(repoRoot, file), "utf8")),
  );
  assert.deepEqual(
    offenders,
    [],
    "GitHub deletes Actions runs after this repository's 7-day retention, so a run link breaks the merge-queue link check. Link the pull request that recorded the measurement and keep the run ID as plain text.",
  );
});

test("Lychee exempts no Actions run page", () => {
  const lines = readFileSync(join(repoRoot, ".lycheeignore"), "utf8")
    .split(/\r?\n/)
    .filter((line) => line && !line.startsWith("#"));
  assert.deepEqual(
    lines.filter((line) => /runs/u.test(line)),
    [],
  );
  const patterns = lines.map((line) => new RegExp(line));
  for (const owner of ["jongleberry", "jonathanong"]) {
    for (const url of [
      `https://github.com/${owner}/no-mistakes/actions/runs/1`,
      `https://github.com/${owner}/no-mistakes/actions/runs/1/job/2`,
      `https://github.com/${owner}/no-mistakes/runs/2`,
    ]) {
      assert.equal(
        patterns.some((pattern) => pattern.test(url)),
        false,
        url,
      );
    }
  }
});
