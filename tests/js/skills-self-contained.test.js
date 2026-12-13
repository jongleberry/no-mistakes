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

const fencedBlock = /^(```|~~~)[^\n]*\n[\s\S]*?^\1[^\n]*$/gm;
const inlineCode = /`[^`\n]*`/g;

// Pull `.md` references out of inline-code spans and markdown links — the two
// conventions these skills use to point at docs. A link inside a fenced block
// or an inline code span is example text, not a link, so links are read from
// prose only.
function extractMarkdownRefs(content) {
  const refs = [];
  for (const match of content.matchAll(/`([^`\n]+\.md)`/g)) {
    refs.push({ ref: match[1], kind: "code" });
  }
  const prose = content.replace(fencedBlock, "").replace(inlineCode, "");
  for (const match of prose.matchAll(/\]\(([^)\s]+\.md)(?:#[^)]*)?\)/g)) {
    refs.push({ ref: match[1], kind: "link" });
  }
  return refs;
}

const ruleReferenceDir = `${sep}references${sep}rules${sep}`;

// A rule reference's examples name Markdown files as data (`README.md`,
// `docs/guide.md`), so only its links are document references; the split
// rewrites every real pointer into a link to a bundled copy. Backticked names
// in other skill files are document references too.
function isDocumentReference(file, { kind }) {
  return kind === "link" || !file.includes(ruleReferenceDir);
}

test("rule references treat backticked example filenames as data", () => {
  const ruleFile = join(pluginsDir, "x", "skills", "x", "references", "rules", "r.md");
  const skillFile = join(pluginsDir, "x", "skills", "x", "SKILL.md");
  assert.equal(isDocumentReference(ruleFile, { ref: "README.md", kind: "code" }), false);
  assert.equal(isDocumentReference(ruleFile, { ref: "docs/README.md", kind: "code" }), false);
  assert.equal(isDocumentReference(ruleFile, { ref: "README.md", kind: "link" }), true);
  assert.equal(isDocumentReference(skillFile, { ref: "README.md", kind: "code" }), true);
});

test("links inside fenced blocks are example text", () => {
  const refs = extractMarkdownRefs(
    "See [why](why.md).\n\n```md\n- [Guide](guide.md)\n```\n\n~~~\n[x](x.md)\n~~~\n",
  );
  assert.deepEqual(refs, [{ ref: "why.md", kind: "link" }]);
});

test("links inside inline code spans are example text", () => {
  const refs = extractMarkdownRefs(
    'The form `- <a id="g"></a>[Guide](guide.md)` passes; see [why](why.md).\n',
  );
  assert.deepEqual(refs, [{ ref: "why.md", kind: "link" }]);
});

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

    for (const found of extractMarkdownRefs(readFileSync(file, "utf8"))) {
      const { ref } = found;
      if (urlScheme.test(ref) || !isDocumentReference(file, found)) {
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

const references = join(pluginsDir, "no-mistakes/skills/no-mistakes/references");

test("bundled references keep content or subsections under each heading", () => {
  const { fromMarkdown } = require("mdast-util-from-markdown");
  const empty = [];
  for (const file of walkMarkdown(references)) {
    const nodes = fromMarkdown(readFileSync(file, "utf8")).children.filter(
      (node) => node.type !== "html",
    );
    for (const [index, node] of nodes.entries()) {
      if (node.type !== "heading") continue;
      const next = nodes[index + 1];
      if (!next || (next.type === "heading" && next.depth <= node.depth)) {
        empty.push(`${relative(references, file)}:${node.position.start.line}`);
      }
    }
  }
  assert.deepEqual(empty, [], "empty reference sections");
});

test("the bundled Node guide links every topic and retains section pointers", () => {
  const { fromMarkdown } = require("mdast-util-from-markdown");
  const guide = readFileSync(join(references, "docs/node-api.md"), "utf8");
  const nodes = fromMarkdown(guide).children;
  const topics = readdirSync(join(repoRoot, "docs/node-api")).filter((file) =>
    file.endsWith(".md"),
  );
  for (const topic of topics) {
    assert.ok(guide.includes(`](node-api/${topic})`), topic);
  }
  for (const [title, topic] of [
    ["Invocation Lock And Timeouts", "invocation"],
    ["Agent Defaults", "agent-defaults"],
    ["Selected TypeScript and JavaScript module facts", "typescript-modules"],
    ["Declared runner config deadlines", "runner-deadlines"],
    ["Live phase progress", "progress"],
    ["Effect alternatives", "effect-alternatives"],
  ]) {
    const index = nodes.findIndex(
      (node) => node.type === "heading" && node.children[0]?.value === title,
    );
    assert.notEqual(index, -1, title);
    const paragraph = nodes[index + 1];
    assert.ok(
      paragraph?.type === "paragraph" &&
        paragraph.children.some(
          (child) => child.type === "link" && child.url === `node-api/${topic}.md`,
        ),
      title,
    );
  }
});

function repositoryLinks(content) {
  const links = [];
  for (const [, href] of content.matchAll(/\]\((https?:\/\/[^)\s]+)/gi)) {
    const { hostname, pathname } = new URL(href);
    const [, owner, repo] = pathname.toLowerCase().split("/");
    if (
      (["github.com", "www.github.com", "raw.githubusercontent.com"].includes(hostname) &&
        owner === "jongleberry" &&
        repo === "no-mistakes") ||
      (hostname === "jongleberry.github.io" && owner === "no-mistakes")
    ) {
      links.push(href);
    }
  }
  return links;
}

test("split references can cite outside authorities but must bundle repository docs", () => {
  const authority = readFileSync("fixtures/skill-links/authority.md", "utf8");
  assert.deepEqual(repositoryLinks(authority), []);
  const links = readFileSync("fixtures/skill-links/repository.md", "utf8")
    .replaceAll("OWNER", "jongleberry")
    .replaceAll("REPO", "no-mistakes");
  assert.deepEqual(repositoryLinks(links), [
    "https://github.com/jongleberry/no-mistakes/blob/main/docs/a.md",
    "https://raw.githubusercontent.com/jongleberry/no-mistakes/main/docs/a.md",
    "https://jongleberry.github.io/no-mistakes/guide",
  ]);
});

test("split rule references do not link back to this repository", () => {
  const rulesDir = join(
    repoRoot,
    "plugins",
    "no-mistakes",
    "skills",
    "no-mistakes",
    "references",
    "rules",
  );
  const manifest = JSON.parse(
    readFileSync(join(repoRoot, "scripts", "skill-references.json"), "utf8"),
  );
  const copiedRuleDocs = new Set(
    manifest
      .map((entry) => entry.doc)
      .filter((doc) => doc.startsWith("docs/rules/"))
      .map((doc) => doc.slice("docs/rules/".length)),
  );
  const violations = [];
  for (const name of readdirSync(rulesDir)) {
    if (!name.endsWith(".md") || copiedRuleDocs.has(name)) continue;
    const file = join(rulesDir, name);
    const content = readFileSync(file, "utf8");
    for (const href of repositoryLinks(content)) {
      violations.push(`${relative(repoRoot, file)}: ${href}`);
    }
  }
  assert.deepEqual(
    violations,
    [],
    `Split rule references must be self-contained; keep the cited fact in the reference instead of linking back to this repository:\n${violations.join("\n")}`,
  );
});

test("bundled copies of docs pages match docs/", () => {
  const { checkRepository } = require("../../scripts/skill-references.cjs");
  const { problems } = checkRepository();
  const lines = problems.map((problem) => `${problem.file}: ${problem.problem}`);
  assert.deepEqual(
    lines,
    [],
    `Bundled copies must match docs/. Regenerate them with \`node scripts/skill-references.cjs --write\`, do not hand-edit them:\n${lines.join("\n")}`,
  );
});

test("bundled copies keep links to canonical rule references", () => {
  const { check, header } = require("../../scripts/skill-references.cjs");
  const copy = "plugins/no-mistakes/skills/no-mistakes/references/docs/a.md";
  const reference = "plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-a.md";
  const body = `${header("docs/a.md")}# Title\n\nSee [the rule](../rules/postgres-a.md) and [the reference](../rules/postgres-a.md).\n`;
  const io = {
    readDoc: (doc) =>
      doc === "docs/a.md"
        ? "# Title\n\nSee [the rule](./rules/postgres-a.md) and [the reference](../plugins/no-mistakes/skills/no-mistakes/references/rules/postgres-a.md).\n"
        : null,
    readCopy: (file) => ({ [copy]: body, [reference]: "# canonical\n" })[file] ?? null,
    listCopyFiles: () => [
      [copy, body],
      [reference, "# canonical\n"],
    ],
  };

  assert.deepEqual(check([{ doc: "docs/a.md", kind: "pure" }], io), []);
});

test("bundled copy links to directories are not probed as files", () => {
  const { check } = require("../../scripts/skill-references.cjs");
  const directory = "plugins/no-mistakes/skills/no-mistakes/references/docs/configuration/";
  const io = {
    readDoc: (doc) =>
      doc === "docs/a.md" ? "# Title\n\nSee [the guides](./configuration/).\n" : null,
    readCopy: (file) => {
      if (file === directory) throw new Error("EISDIR: illegal operation on a directory");
      return null;
    },
    listCopyFiles: () => [],
  };

  assert.doesNotThrow(() => check([{ doc: "docs/a.md", kind: "pure" }], io));
});

test("the copy check flags a title edit, a missing source, a missing copy, and an unlisted copy", () => {
  const { check, header } = require("../../scripts/skill-references.cjs");
  const copyFile = (doc) =>
    `plugins/no-mistakes/skills/no-mistakes/references/docs/${doc.slice("docs/".length)}`;
  const manifest = [{ doc: "docs/a.md", kind: "pure" }];
  const io = (docs, copies) => ({
    readDoc: (doc) => docs[doc] ?? null,
    readCopy: (file) => copies[file] ?? null,
    listCopyFiles: () => Object.entries(copies),
  });
  const current = { [copyFile("docs/a.md")]: `${header("docs/a.md")}# Title\n\nBody.\n` };

  assert.deepEqual(check(manifest, io({ "docs/a.md": "# Title\n\nBody.\n" }, current)), []);

  const edited = check(manifest, io({ "docs/a.md": "# New title\n\nBody.\n" }, current));
  assert.deepEqual(
    edited.map((problem) => problem.problem),
    ["differs from docs/a.md"],
  );

  const missingSource = check(manifest, io({}, current));
  assert.match(missingSource[0].problem, /names docs\/a\.md, which no longer exists/);

  const missingCopy = check(manifest, io({ "docs/a.md": "# Title\n\nBody.\n" }, {}));
  assert.match(missingCopy[0].problem, /listed in scripts\/skill-references\.json but missing/);

  const unlisted = check([], io({}, current));
  assert.match(unlisted[0].problem, /copies docs\/a\.md but is not listed/);
});

test.each(["sample.md", "bom.md"])(
  "bundled references preserve code and rewrite links in %s",
  (file) => {
    const { check, header } = require("../../scripts/skill-references.cjs");
    const doc = `docs/${file}`;
    const source = readFileSync(join(repoRoot, "fixtures/skill-references", file), "utf8");
    const expected =
      header(doc) +
      source.replace("[notes](notes.md)", "notes").replace("[`sample`](notes.md)", "`sample`");
    const io = {
      readDoc: () => source,
      readCopy: () => expected,
      listCopyFiles: () => [],
    };

    assert.deepEqual(check([{ doc, kind: "pure" }], io), []);
  },
);
