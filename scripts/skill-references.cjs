// Regenerates the copies of docs/ pages that the no-mistakes skill bundles, so the skill is
// self-contained (an agent never follows a link to this repository's own docs).
//
//   node scripts/skill-references.cjs          # report committed copies that differ from docs/
//   node scripts/skill-references.cjs --write  # regenerate every copy from docs/
//
// scripts/skill-references.json lists every copy. A "pure" copy is a whole file that starts with a
// header comment naming its docs source; a "section" copy is the text after "## Full reference
// (copied from docs/rules/<rule>.md)" at the end of a rule file whose hand-written setup passage
// sits above it. The check fails when a listed copy is missing, stale, or names a docs page that
// no longer exists, and when a copy on disk is not listed. Add a copy by adding its entry.
// Links to other bundled copies and canonical skill references stay as relative links; every
// other link to this repository drops to its label text. Nothing else is rewritten: code spans
// and fences are copied byte for byte.
// tests/js/skills-self-contained.test.js runs the check, so a docs/ edit fails CI until the copy
// is regenerated with `--write`.
const fs = require("node:fs");
const path = require("node:path");

const { dest, rewriteDocCopy } = require("./skill-reference-links.cjs");

const repoRoot = path.join(__dirname, "..");
const skillDir = path.join(repoRoot, "plugins", "no-mistakes", "skills", "no-mistakes");
const marker = (doc) => `\n\n## Full reference (copied from ${doc})\n\n`;

const header = (doc) =>
  `<!-- Copied from ${doc} by scripts/skill-references.cjs. Edit the source, then run \`node scripts/skill-references.cjs --write\`. -->\n\n`;
const copyPath = (doc) => `plugins/no-mistakes/skills/no-mistakes/${dest(doc)}`;
const MANIFEST = "scripts/skill-references.json";

// Compares every copy listed in the manifest with what docs/ now produces. `io.readDoc(doc)` and
// `io.readCopy(file)` return a file's text, or null when it does not exist; `io.listCopyFiles()`
// returns `[file, text]` pairs for every markdown file under the skill's references/.
// Each problem names the copy file and says what is wrong; `expected` is the text to write.
function check(manifest, io) {
  const targets = new Set(
    manifest.filter((entry) => io.readDoc(entry.doc) !== null).map((entry) => entry.doc),
  );
  const copies = io.listCopyFiles();
  const copyFiles = new Set(copies.map(([file]) => file));
  const problems = [];
  for (const { doc, kind } of manifest) {
    const file = copyPath(doc);
    const source = io.readDoc(doc);
    if (source === null) {
      problems.push({
        file,
        problem: `names ${doc}, which no longer exists; remove it from ${MANIFEST}`,
      });
      continue;
    }
    const current = io.readCopy(file);
    const body = rewriteDocCopy(doc, source, targets, (target) => copyFiles.has(copyPath(target)));
    let expected = header(doc) + body;
    if (current === null) {
      // A missing section copy has lost its hand-written setup passage, which cannot be regenerated.
      problems.push({
        file,
        problem: `is listed in ${MANIFEST} but missing`,
        expected: kind === "pure" ? expected : null,
      });
      continue;
    }
    if (kind === "section") {
      const at = current.indexOf(marker(doc));
      if (at === -1) {
        problems.push({
          file,
          problem: `lost its "Full reference (copied from ${doc})" heading`,
          expected: null,
        });
        continue;
      }
      expected = current.slice(0, at + marker(doc).length) + body;
    }
    if (expected !== current) problems.push({ file, problem: `differs from ${doc}`, expected });
  }
  const listed = new Set(manifest.map((entry) => copyPath(entry.doc)));
  const named = [
    /^<!-- Copied from (docs\/\S+) by scripts\/skill-references\.cjs/,
    /\n## Full reference \(copied from (docs\/\S+)\)\n/,
  ];
  for (const [file, text] of copies) {
    const hit = named.map((re) => re.exec(text)).find(Boolean);
    if (hit && !listed.has(copyPath(hit[1]))) {
      problems.push({ file, problem: `copies ${hit[1]} but is not listed in ${MANIFEST}` });
    }
  }
  return problems;
}

function walk(dir) {
  return fs.readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    const full = path.join(dir, e.name);
    if (e.isDirectory()) return walk(full);
    return e.name.endsWith(".md") ? [full] : [];
  });
}

const rel = (file) => path.relative(repoRoot, file).split(path.sep).join("/");
const readOrNull = (file) => (fs.existsSync(file) ? fs.readFileSync(file, "utf8") : null);
const diskIo = {
  readDoc: (doc) => readOrNull(path.join(repoRoot, doc)),
  readCopy: (file) => readOrNull(path.join(repoRoot, file)),
  listCopyFiles: () =>
    walk(path.join(skillDir, "references")).map((file) => [
      rel(file),
      fs.readFileSync(file, "utf8"),
    ]),
};

function checkRepository() {
  const manifest = JSON.parse(fs.readFileSync(path.join(repoRoot, MANIFEST), "utf8"));
  return { manifest, problems: check(manifest, diskIo) };
}

if (require.main === module) {
  const { manifest, problems } = checkRepository();
  if (process.argv.includes("--write")) {
    const writable = problems.filter((p) => typeof p.expected === "string");
    for (const p of writable) {
      fs.mkdirSync(path.dirname(path.join(repoRoot, p.file)), { recursive: true });
      fs.writeFileSync(path.join(repoRoot, p.file), p.expected);
    }
    for (const p of problems.filter((q) => !writable.includes(q)))
      console.log(`cannot regenerate ${p.file}: ${p.problem}`);
    console.log(`regenerated ${writable.length} of ${manifest.length} bundled copies`);
    process.exitCode = problems.length > writable.length ? 1 : 0;
  } else {
    for (const p of problems) console.log(`${p.file}: ${p.problem}`);
    console.log(`${problems.length} of ${manifest.length} bundled copies need attention`);
    process.exitCode = problems.length ? 1 : 0;
  }
}

module.exports = { check, checkRepository, header };
