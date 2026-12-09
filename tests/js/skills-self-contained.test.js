const assert = require("node:assert/strict");
const { existsSync, readdirSync, readFileSync } = require("node:fs");
const { dirname, join, relative, resolve, sep } = require("node:path");

const repoRoot = join(__dirname, "..", "..");
const pluginsDir = join(repoRoot, "plugins");
const skillsDirs = readdirSync(pluginsDir, { withFileTypes: true })
  .filter((entry) => entry.isDirectory())
  .map((entry) => join(pluginsDir, entry.name, "skills"))
  .filter((dir) => existsSync(dir));

// Absolute URLs (https://…, etc.) travel with the skill, so they are allowed.
// Bare relative paths do not — they only resolve in this repo, not in a consumer
// that synced the skill via `npx skills`.
const urlScheme = /^[a-z][a-z0-9+.-]*:/i;

function walkMarkdown(dir) {
  const files = [];
  for (const entry of readdirSync(dir, { withFileTypes: true })) {
    const full = join(dir, entry.name);
    if (entry.isDirectory()) {
      files.push(...walkMarkdown(full));
    } else if (entry.isFile() && entry.name.endsWith(".md")) {
      files.push(full);
    }
  }
  return files;
}

// A skill's own root is `plugins/<plugin>/skills/<name>`; only files under it survive the sync.
function skillRootFor(skillsDir, file) {
  const [name] = relative(skillsDir, file).split(sep);
  return join(skillsDir, name);
}

// Pull `.md` references out of inline-code spans and markdown links — the two
// conventions these skills use to point at docs.
function extractMarkdownRefs(content) {
  const refs = [];
  for (const match of content.matchAll(/`([^`\n]+\.md)`/g)) {
    refs.push(match[1]);
  }
  for (const match of content.matchAll(/\]\(([^)\s]+\.md)(?:#[^)]*)?\)/g)) {
    refs.push(match[1]);
  }
  return refs;
}

test("skill markdown has no link-less 'See <label>.' pointers", () => {
  const dead = [];
  for (const skillsDir of skillsDirs) {
    for (const file of walkMarkdown(skillsDir)) {
      readFileSync(file, "utf8")
        .split("\n")
        .forEach((line, index) => {
          if (/^[Ss]ee [^[(`]*\.$/.test(line)) {
            dead.push(`${relative(repoRoot, file)}:${index + 1}: ${line}`);
          }
        });
    }
  }
  assert.deepEqual(
    dead,
    [],
    `A pointer without a link sends an agent nowhere; bundle the target and link it, or delete the sentence:\n${dead.join("\n")}`,
  );
});

test("skill markdown only references documents inside its own skill directory", () => {
  const violations = [];

  const files = skillsDirs.flatMap((skillsDir) =>
    walkMarkdown(skillsDir).map((file) => [skillsDir, file]),
  );
  for (const [skillsDir, file] of files) {
    const skillRoot = skillRootFor(skillsDir, file);
    const where = relative(repoRoot, file);

    for (const ref of extractMarkdownRefs(readFileSync(file, "utf8"))) {
      if (urlScheme.test(ref)) {
        continue;
      }
      const target = resolve(dirname(file), ref);
      if (target !== skillRoot && !target.startsWith(skillRoot + sep)) {
        violations.push(`${where}: \`${ref}\` resolves outside its skill directory`);
      } else if (!existsSync(target)) {
        violations.push(`${where}: \`${ref}\` does not exist within the skill`);
      }
    }
  }

  assert.deepEqual(
    violations,
    [],
    `Skill docs must be self-contained so they survive \`npx skills\` sync; ` +
      `use an absolute URL for upstream docs instead:\n${violations.join("\n")}`,
  );
});

test("bundled copies of docs pages match docs/", () => {
  const { regenerate } = require("../../scripts/skill-references.cjs");
  const stale = regenerate()
    .filter((copy) => copy.expected !== copy.current)
    .map((copy) => copy.file);
  assert.deepEqual(
    stale,
    [],
    `These bundled copies differ from their docs/ source. Regenerate them with \`node scripts/skill-references.cjs --write\`, do not hand-edit them:\n${stale.join("\n")}`,
  );
});
