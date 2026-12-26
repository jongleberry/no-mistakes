import assert from "node:assert/strict";
import { isUtf8 } from "node:buffer";
import { execFileSync } from "node:child_process";
import { cpSync, lstatSync, mkdtempSync, readFileSync, renameSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import { test } from "node:test";
import { parse } from "yaml";

const root = join(import.meta.dirname, "../..");
const CONSUMER_TOKENS = ["voucha", "@data-stores/valkey", "voucha.ai"];

function visibleFiles(cwd) {
  const list = (...flags) =>
    execFileSync("git", ["ls-files", "-z", "--exclude-per-directory=.gitignore", ...flags], {
      cwd,
      encoding: "utf8",
      maxBuffer: 16 * 1024 * 1024,
    })
      .split("\0")
      .filter(Boolean);
  const ignored = new Set(list("--cached", "--ignored"));
  return list("--cached", "--others").filter(
    (path) => !ignored.has(path) && lstatSync(join(cwd, path), { throwIfNoEntry: false })?.isFile(),
  );
}

test("the repository README documents test frameworks and links to the project guides", () => {
  const readme = readFileSync(join(root, "README.md"), "utf8");
  for (const text of ["<playwright\\|vitest>", "(docs/feature-parity.md)", "(docs/why.md)"])
    assert.ok(readme.includes(text), `README.md must contain ${text}`);
});

// The Rust docs test checks docs/rules and the skill; the root README is not a Rust input.
function untargetedExamples(markdown) {
  return [...markdown.matchAll(/^```yaml\n(.*?)^```$/gmsu)]
    .flatMap(([, code]) => parse(code)?.rules ?? [])
    .filter((entry) => !entry.repository?.trim())
    .filter((entry) => entry.enabled !== false && entry.rule !== "assert-no-fetch")
    .filter((entry) => entry.scope !== "repository" && !entry.projects?.length)
    .map((entry) => entry.rule);
}

test("rule examples in the repository README have a target", () => {
  const readme = readFileSync(join(root, "README.md"), "utf8");
  assert.ok(readme.includes("\nrules:\n"), "README.md must show a rules example");
  assert.deepEqual(
    untargetedExamples(readme),
    [],
    "An entry without a target stops the run; add `scope: repository` or `projects`.",
  );
  const example = "```yaml\nrules:\n  - rule: unique-exports\n    include: [src/**]\n```\n";
  assert.deepEqual(untargetedExamples(example), ["unique-exports"]);
});

const HASH_LOCKED_NOTES = new Set([
  "docs/performance/2238/39488578982/README.md",
  "docs/performance/2238/39488578982/tables.md",
]);
const ACTIONS_RUN_LINK = /https?:\/\/github\.com\/[\w.-]+\/no-mistakes\/(?:actions\/)?runs\/\d/u;

test("markdown cites pull requests, not Actions run pages", () => {
  const files = execFileSync("git", ["ls-files", "-z", "--", "*.md", "*.mdx"], {
    cwd: root,
    encoding: "utf8",
  })
    .split("\0")
    .filter(Boolean);
  const offenders = files.filter(
    (file) =>
      !HASH_LOCKED_NOTES.has(file) && ACTIONS_RUN_LINK.test(readFileSync(join(root, file), "utf8")),
  );
  assert.deepEqual(
    offenders,
    [],
    "GitHub deletes Actions runs after 7-day retention; cite the pull request instead.",
  );
});

test("consumer identifiers occur only in the documented denylist", () => {
  const denylist = ".github/scripts/repository-doc-policy.test.mts";
  const source = readFileSync(join(root, denylist), "utf8").toLowerCase();
  const declaration = `const consumer_tokens = [${CONSUMER_TOKENS.map((token) => JSON.stringify(token)).join(", ")}];`;
  assert.ok(source.includes(declaration), "keep the denylist exception in its token declaration");
  for (const [index, token] of CONSUMER_TOKENS.entries())
    assert.equal(
      source.split(token).length - 1,
      [2, 1, 1][index],
      `denylist occurrences of ${token}`,
    );

  const violations = [];
  for (const path of visibleFiles(root)) {
    if (path === denylist) continue;
    const bytes = readFileSync(join(root, path));
    if (!isUtf8(bytes)) continue;
    const lines = bytes.toString().toLowerCase().split("\n");
    for (const [index, line] of lines.entries()) {
      for (const token of CONSUMER_TOKENS) {
        if (line.includes(token))
          violations.push(`${path}:${index + 1} contains a forbidden consumer identifier`);
      }
    }
  }
  assert.ok(violations.length === 0, violations.sort().join("\n"));
});

test("the identifier scan includes root and agent docs and excludes ignored files and Git metadata", (t) => {
  const fixture = mkdtempSync(join(tmpdir(), "identifier-inventory-"));
  t.after(() => rmSync(fixture, { recursive: true, force: true }));
  cpSync(join(root, "test-cases/docs/identifier-inventory/fixture"), fixture, { recursive: true });
  execFileSync("git", ["init", "-q"], { cwd: fixture });

  renameSync(join(fixture, ".git.fixture/config"), join(fixture, ".git/fixture"));
  assert.deepEqual(visibleFiles(fixture).sort(), [
    ".gitignore",
    "README.md",
    "skills/no-mistakes/SKILL.md",
    "skills/no-mistakes/references/example.md",
  ]);
});
