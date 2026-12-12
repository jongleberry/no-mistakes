const { posix } = require("node:path");
const { fromMarkdown } = require("mdast-util-from-markdown");

const SKILL_PREFIX = "plugins/no-mistakes/skills/no-mistakes/";
const MAIN = "https://github.com/jongleberry/no-mistakes/";
const DOC_URL =
  /^https:\/\/github\.com\/jongleberry\/no-mistakes\/(?:blob|tree)\/main\/(docs\/[^)\s`>"#]+\.md)(#[^)\s`>"]*)?/;
const S1 = "\x01";
const S2 = "\x02";
const SENT_SPLIT = new RegExp("((?<=[.!?])\\s+(?=[A-Z`[" + S1 + "*]))");

const dest = (doc) =>
  doc.startsWith("docs/rules/")
    ? `references/rules/${doc.slice("docs/rules/".length)}`
    : `references/docs/${doc.slice("docs/".length)}`;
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
  const tokens = text.split(SENT_SPLIT);
  const out = [];
  for (let i = 0; i < tokens.length; i += 2) {
    const sent = tokens[i];
    const sep = i + 1 < tokens.length ? tokens[i + 1] : "";
    if (dropSentence(sent)) continue;
    out.push(sent, sep);
  }
  if (out.length && tokens[tokens.length - 1].trim() !== "" && out.length % 2 === 0) out.pop();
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

// A path in backticks that only exists in the repository would fail the skill's self-containment test.
const WORDINGS = [["`codebase-intel/README.md`", "codebase-intel/README (fixture)"]];

// Keep code opaque even inside link labels. Use source slices because Markdown normalizes
// whitespace in node values. Retain fence boundaries for the sentence cleanup pass.
function protectCode(source) {
  // The Markdown parser excludes a leading byte order mark from source offsets.
  const bomLength = source.startsWith("\uFEFF") ? 1 : 0;
  const snippets = [];
  let text = "";
  let cursor = 0;
  function visit(node) {
    if (node.type !== "inlineCode" && node.type !== "code") {
      node.children?.forEach(visit);
      return;
    }
    const { start, end } = node.position;
    const startOffset = start.offset + bomLength;
    const endOffset = end.offset + bomLength;
    const delimiter = node.type === "code" ? "```" : "`";
    text += source.slice(cursor, startOffset) + delimiter + "\uE000" + snippets.length + delimiter;
    snippets.push(source.slice(startOffset, endOffset));
    cursor = endOffset;
  }
  visit(fromMarkdown(source));
  return {
    text: text + source.slice(cursor),
    restore: (value) => value.replace(/(```|`)\uE000(\d+)\1/g, (_, ticks, i) => snippets[i]),
  };
}

function rewriteDocCopy(doc, text, targets, targetExists = () => false) {
  const srcdir = posix.dirname(doc);
  const here = dest(doc);
  const mark = (label, bang) => (bang ? label : S1 + label + S2);
  const link = /(!?)\[([^\]]*)\]\(([^)\s]+)(?:\s+"[^"]*")?\)/g;
  const code = protectCode(text);
  const out = code.text.split(/(```[\s\S]*?```)/).map((part) => {
    if (part.startsWith("```")) return part;
    let rewritten = part.replace(link, (whole, bang, label, href) => {
      if (href.startsWith("#") || href.startsWith("mailto:")) return whole;
      if (/^https?:/.test(href)) {
        const u = DOC_URL.exec(href);
        if (u && (targets.has(u[1]) || targetExists(u[1])) && !bang)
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
      if (!bang && tgt.startsWith(SKILL_PREFIX)) {
        const skillTarget = tgt.slice(SKILL_PREFIX.length);
        return `[${label}](${posix.relative(posix.dirname(here), skillTarget)}${anchor ? `#${anchor}` : ""})`;
      }
      if (!bang && (targets.has(tgt) || targetExists(tgt)))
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
  const joined = WORDINGS.reduce(
    (t, [from, to]) => t.replaceAll(from, to),
    code.restore(dropDeadSentences(out.join(""))),
  );
  return `${joined.replace(/\n+$/, "")}\n`;
}

module.exports = { dest, rewriteDocCopy };
