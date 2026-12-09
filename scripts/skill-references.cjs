// Regenerates the copies of docs/ pages that the no-mistakes skill bundles, so the skill is
// self-contained (an agent never follows a link to this repository's own docs).
//
//   node scripts/skill-references.cjs          # report committed copies that differ from docs/
//   node scripts/skill-references.cjs --write  # regenerate every copy from docs/
//
// A copy is `references/docs/<page>.md` (pure copy of `docs/<page>.md`), a pure copy under
// `references/rules/<rule>.md`, or the section after "## Full reference (copied from
// docs/rules/<rule>.md)" at the end of a rule file whose hand-written setup passage sits above it.
// Links to other bundled copies stay as relative links; every other link to this repository drops
// to its label text. Nothing else is rewritten: code spans and fences are copied byte for byte.
// tests/js/skills-self-contained.test.js runs the check, so a docs/ edit fails CI until the copy
// is regenerated with `--write`.
const fs = require("node:fs");
const path = require("node:path");

const repoRoot = path.join(__dirname, "..");
const skillDir = path.join(repoRoot, "plugins", "no-mistakes", "skills", "no-mistakes");
const MAIN = "https://github.com/jongleberry/no-mistakes/";
const URLDOC =
  /^https:\/\/github\.com\/jongleberry\/no-mistakes\/(?:blob|tree)\/main\/(docs\/[^)\s`>"#]+\.md)(#[^)\s`>"]*)?/;
const S1 = "\x01";
const S2 = "\x02";
const SENT_SPLIT = /((?<=[.!?])\s+(?=[A-Z`[\x01*]))/;

const posix = path.posix;
const dest = (doc) =>
  doc.startsWith("docs/rules/")
    ? `references/rules/${doc.slice("docs/rules/".length)}`
    : `references/docs/${doc.slice("docs/".length)}`;
const marker = (doc) => `\n\n## Full reference (copied from ${doc})\n\n`;

function relLink(here, toDoc) {
  return posix.relative(posix.dirname(here), dest(toDoc));
}

function dropSentence(sentence) {
  const t = sentence.trim();
  if (!t.includes(S1)) return false;
  if (/^(?:Also )?[Ss]ee\b/.test(t)) return true;
  const rest = t.replace(new RegExp(`${S1}[^${S2}]*${S2}`, "g"), "");
  return /^[\s,;.]*(?:and[\s,;.]*)*$/.test(rest);
}

function filterSentences(text) {
  const toks = text.split(SENT_SPLIT);
  const out = [];
  for (let i = 0; i < toks.length; i += 2) {
    const sent = toks[i];
    const sep = i + 1 < toks.length ? toks[i + 1] : "";
    if (dropSentence(sent)) continue;
    out.push(sent, sep);
  }
  if (out.length && toks[toks.length - 1].trim() !== "" && out.length % 2 === 0) out.pop();
  return out.join("");
}

// Removes the sentences whose only content was a link that was dropped (marked with S1 and S2).
function dropDeadSentences(text) {
  return text
    .split(/(```[\s\S]*?```)/)
    .map((part) => {
      if (part.startsWith("```") || !part.includes(S1)) return part;
      return part
        .split(/(\n\s*\n)/)
        .map((block) => {
          if (!block.includes(S1) || /^\n\s*\n$/.test(block)) return block;
          const lines = block.split("\n");
          const structured = lines.some((l) => /^\s*(?:[-*]\s|\d+\.\s|\||#)/.test(l));
          if (!structured) return filterSentences(block);
          const kept = [];
          for (const l of lines) {
            const trimmed = l.trimStart();
            if (!l.includes(S1) || trimmed.startsWith("|") || trimmed.startsWith("#")) {
              kept.push(l);
              continue;
            }
            const m = /^(\s*(?:[-*]\s+|\d+\.\s+)?)(.*)$/.exec(l);
            const body = filterSentences(m[2]);
            if (body.trim()) kept.push(m[1] + body);
          }
          return kept.join("\n");
        })
        .join("");
    })
    .join("")
    .replaceAll(S1, "")
    .replaceAll(S2, "");
}

// A backticked path that only exists in the repository would fail the skill's self-containment test.
const WORDINGS = [["`codebase-intel/README.md`", "codebase-intel/README (fixture)"]];

function rewriteDocCopy(doc, text, targets) {
  const srcdir = posix.dirname(doc);
  const here = dest(doc);
  const mark = (label, bang) => (bang ? label : S1 + label + S2);
  const link = /(!?)\[([^\]]*)\]\(([^)\s]+)(?:\s+"[^"]*")?\)/g;
  const out = text.split(/(```[\s\S]*?```)/).map((part) => {
    if (part.startsWith("```")) return part;
    let rewritten = part.replace(link, (whole, bang, label, href, offset, str) => {
      if (href.startsWith("#") || href.startsWith("mailto:")) return whole;
      // `x["get"](...)` is code, not a link.
      if (offset > 0 && /[\w)\]]/.test(str[offset - 1])) return whole;
      if (/^https?:/.test(href)) {
        const u = URLDOC.exec(href);
        if (u && targets.has(u[1]) && !bang)
          return `[${label}](${relLink(here, u[1])}${u[2] || ""})`;
        if (href.includes(MAIN)) return mark(label, bang);
        return whole;
      }
      const [pathPart, anchor] = [
        href.split("#")[0],
        href.includes("#") ? href.slice(href.indexOf("#") + 1) : "",
      ];
      let tgt = posix.normalize(posix.join(srcdir, pathPart));
      if (tgt.startsWith("docs/docs/")) tgt = tgt.slice(5);
      if (!bang && targets.has(tgt))
        return `[${label}](${relLink(here, tgt)}${anchor ? `#${anchor}` : ""})`;
      return mark(label, bang);
    });
    rewritten = rewritten.replace(
      /^\[[^\]]+\]:\s+https:\/\/github\.com\/jongleberry\/no-mistakes\/.*\n?/gm,
      "",
    );
    return rewritten.replace(
      /https:\/\/github\.com\/jongleberry\/no-mistakes\/(?:(?:blob|tree)\/[^/\s)]+\/)?/g,
      "",
    );
  });
  const joined = WORDINGS.reduce((t, [from, to]) => t.replaceAll(from, to), out.join(""));
  return `${dropDeadSentences(joined).replace(/\n+$/, "")}\n`;
}

function walk(dir) {
  return fs.readdirSync(dir, { withFileTypes: true }).flatMap((e) => {
    const full = path.join(dir, e.name);
    if (e.isDirectory()) return walk(full);
    return e.name.endsWith(".md") ? [full] : [];
  });
}

// Every docs page that has a bundled copy: a copy under references/docs, or a rule file that
// carries the full-reference marker or is itself a pure copy (starts with the page's own title).
function bundledCopies() {
  const copies = [];
  for (const file of walk(path.join(repoRoot, "docs"))) {
    const doc = posix.relative(repoRoot.split(path.sep).join("/"), file.split(path.sep).join("/"));
    const target = path.join(skillDir, dest(doc));
    if (!fs.existsSync(target)) continue;
    const current = fs.readFileSync(target, "utf8");
    const title = fs.readFileSync(file, "utf8").split("\n")[0];
    if (current.includes(marker(doc))) copies.push({ doc, target, kind: "section", current });
    else if (!doc.startsWith("docs/rules/") || current.split("\n")[0] === title) {
      copies.push({ doc, target, kind: "pure", current });
    }
  }
  return copies;
}

function regenerate() {
  const copies = bundledCopies();
  const targets = new Set(copies.map((c) => c.doc));
  return copies.map((c) => {
    const body = rewriteDocCopy(
      c.doc,
      fs.readFileSync(path.join(repoRoot, c.doc), "utf8"),
      targets,
    );
    const expected =
      c.kind === "pure"
        ? body
        : c.current.slice(0, c.current.indexOf(marker(c.doc)) + marker(c.doc).length) + body;
    return {
      ...c,
      expected,
      file: posix.relative(repoRoot.split(path.sep).join("/"), c.target.split(path.sep).join("/")),
    };
  });
}

if (require.main === module) {
  const results = regenerate();
  const stale = results.filter((r) => r.expected !== r.current);
  if (process.argv.includes("--write")) {
    for (const r of stale) fs.writeFileSync(r.target, r.expected);
    console.log(`regenerated ${stale.length} of ${results.length} bundled copies`);
  } else {
    for (const r of stale) console.log(`stale: ${r.file}`);
    console.log(`${stale.length} of ${results.length} bundled copies differ from docs/`);
    process.exitCode = stale.length ? 1 : 0;
  }
}

module.exports = { regenerate };
