import assert from "node:assert/strict";
import { spawnSync } from "node:child_process";
import { mkdtempSync, readFileSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import { join } from "node:path";
import test from "node:test";
import { gitHubSource, releaseNotes } from "./release-notes.mts";

const FIXTURES = join(import.meta.dirname, "fixtures/release-notes");
const read = (name) => readFileSync(join(FIXTURES, name), "utf8");
const saved = (body = (number) => read(`${number}.md`)) => ({
  log: () => read("log.txt"),
  description: (number) => ({ body: body(number), bot: false }),
});

function outputFile(t) {
  const dir = mkdtempSync(join(tmpdir(), "release-notes-"));
  t.after(() => rmSync(dir, { recursive: true, force: true }));
  return join(dir, "notes.md");
}

test("writes the sections in order, numbered, with links to the tag", (t) => {
  const file = outputFile(t);
  const { out, err } = releaseNotes(["1.0.0", "v1.1.0", file], saved());
  assert.equal(readFileSync(file, "utf8"), read("page.md"));
  assert.match(out, /: \d+ characters \(entries: 3, pull requests: 3\)\n$/);
  assert.equal(err, "no pull request number, so no note: d4 pushed without a pull request\n");
});

test("removes comments as the parser reads them, nested ones too", (t) => {
  const file = outputFile(t);
  releaseNotes(
    ["1.0.0", "1.1.0", file],
    saved((number) => (number === 101 ? read("comments.md") : "## Release note\nNone.")),
  );
  assert.equal(readFileSync(file, "utf8"), read("comments-page.md"));
});

test("reads a description saved with CRLF line ends", (t) => {
  const file = outputFile(t);
  const source = saved((number) => read(`${number}.md`).replaceAll("\n", "\r\n"));
  releaseNotes(["1.0.0", "1.1.0", file], source);
  assert.equal(readFileSync(file, "utf8"), read("page.md"));
});

test("names every pull request whose section is wrong and writes nothing", (t) => {
  const file = outputFile(t);
  for (const [description, message] of JSON.parse(read("invalid.json"))) {
    assert.throws(
      () => releaseNotes(["1.0.0", "1.1.0", file], saved(() => description)),
      (error) => {
        for (const number of [101, 102, 103]) {
          assert.ok(error.message.includes(`#${number}: ${message}`), error.message);
        }
        return true;
      },
    );
  }
  assert.throws(() => readFileSync(file), { code: "ENOENT" });
});

test("stops at the first description that cannot be read", (t) => {
  const reads = [];
  const source = saved((number) => {
    reads.push(number);
    throw new Error("gh: not logged in");
  });
  assert.throws(() => releaseNotes(["1.0.0", "1.1.0", outputFile(t)], source), /^Error: gh: not/);
  assert.deepEqual(reads, [101]);
});

test("says when the file is too long for a release text", (t) => {
  const long = `## Release note\nSection: checks\n### A\n${"word ".repeat(30_000)}`;
  const { out } = releaseNotes(
    ["1.0.0", "1.1.0", outputFile(t)],
    saved(() => long),
  );
  assert.match(out, /over the 125000 that GitHub takes in a release text: attach the file\n$/);
});

test("lists up to a commit before the tag exists", (t) => {
  const ranges = [];
  const source = {
    log: (range) => (ranges.push(range), read("log.txt")),
    description: () => ({ body: "## Release note\nNone.", bot: false }),
  };
  const file = outputFile(t);
  releaseNotes(["1.0.0", "1.1.0", file], source);
  releaseNotes(["1.0.0", "1.1.0", file, "--until", "origin/main"], source);
  assert.deepEqual(ranges, ["refs/tags/v1.0.0..refs/tags/v1.1.0", "refs/tags/v1.0.0..origin/main"]);
  assert.equal(readFileSync(file, "utf8"), "");
});

test("refuses bad arguments and an empty range", (t) => {
  const file = outputFile(t);
  assert.throws(() => releaseNotes(["1.0.0", file], saved()), /^Error: usage:/);
  assert.throws(() => releaseNotes(["1.0.0", "next", file], saved()), /not a version: next/);
  assert.throws(() => releaseNotes(["1.0.0", "1.1.0", file, "--until=-p"], saved()), /not a commit/);
  const empty = { log: () => "", description: () => "" };
  assert.throws(() => releaseNotes(["1.0.0", "1.1.0", file], empty), /no pull request merged/);
});

test("reads the section of a bot's pull request that has one", (t) => {
  const file = outputFile(t);
  const source = {
    log: () => read("log.txt"),
    description: (number) => ({ body: read(number === 101 ? "bot-note.md" : "bot.md"), bot: true }),
  };
  releaseNotes(["1.0.0", "1.1.0", file], source);
  const page = readFileSync(file, "utf8");
  assert.match(page, /^## Breaking\n\n### A newer cache changes results \(#101\)/);
});

test("refuses a tag left open and an entry it would not publish", (t) => {
  const file = outputFile(t);
  for (const [name, message] of [
    ["open-tag.md", "line 9: close the <details> tag"],
    ["second-entry-after-rule.md", "line 9: not published"],
  ]) {
    const source = saved((number) => (number === 101 ? read(name) : "## Release note\nNone."));
    assert.throws(() => releaseNotes(["1.0.0", "1.1.0", file], source), {
      message: new RegExp(`^#101: ${message}`),
    });
  }
});

test("counts a bot's pull request without a section as None and says so", (t) => {
  const file = outputFile(t);
  const source = {
    log: () => read("log.txt"),
    description: () => ({ body: read("bot.md"), bot: true }),
  };
  const { err } = releaseNotes(["1.0.0", "1.1.0", file], source);
  assert.equal(readFileSync(file, "utf8"), "");
  assert.match(err, /#101: a bot's pull request without a section, counted as None\n#102: /);
});

test("takes None with a reason, and None before an appended block", (t) => {
  for (const body of JSON.parse(read("none.json"))) {
    const file = outputFile(t);
    releaseNotes(
      ["1.0.0", "1.1.0", file],
      saved(() => body),
    );
    assert.equal(readFileSync(file, "utf8"), "", body);
  }
});

test("ends at an appended block, keeps one inside, and quotes mentions", (t) => {
  const file = outputFile(t);
  releaseNotes(
    ["1.0.0", "1.1.0", file],
    saved((number) => (number === 101 ? read("appendix.md") : "## Release note\nNone.")),
  );
  assert.equal(readFileSync(file, "utf8"), read("appendix-page.md"));
});

test("calls git and gh with argument lists", () => {
  const calls = [];
  const source = gitHubSource("/repo", (command, args, options) => {
    calls.push([command, ...args, options.cwd]);
    return command === "gh" ? '{"body":"","bot":false}' : "";
  });
  source.log("refs/tags/v1.0.0..refs/tags/v1.1.0");
  assert.deepEqual(source.description(101), { body: "", bot: false });
  assert.deepEqual(calls, [
    ["git", "log", "--reverse", "--format=%h%x09%s", "refs/tags/v1.0.0..refs/tags/v1.1.0", "--", "/repo"],
    [
      "gh",
      "api",
      "repos/jongleberry/no-mistakes/pulls/101",
      "--jq",
      '{body: (.body // ""), bot: (.user.type == "Bot")}',
      "/repo",
    ],
  ]);
});

test("exits 1 with the usage when run with no arguments", () => {
  const script = join(import.meta.dirname, "release-notes.mts");
  const result = spawnSync(process.execPath, [script], { encoding: "utf8" });
  assert.equal(result.status, 1);
  assert.match(result.stderr, /^usage: release-notes\.mts/);
});
