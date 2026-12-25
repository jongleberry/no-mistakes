// Release note entries, one file each. See CONTRIBUTING.md#release-notes.
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, rmSync, writeFileSync } from "node:fs";
import { join, posix } from "node:path";
import { fromMarkdown } from "mdast-util-from-markdown";
import { parse } from "yaml";

const ENTRY_DIR = "docs/release-notes";
const BLOB_URL = "https://github.com/jongleberry/no-mistakes/blob";
const ENTRY_NAME = /^(\d+)-[a-z0-9]+(?:-[a-z0-9]+)*\.md$/;
const FRONT_MATTER = /^---\n([\s\S]*?)\n---\n([\s\S]*)$/;

const PAGE = "docs/release-notes.md";
// GitHub refuses a longer release text.
const RELEASE_TEXT_LIMIT = 125_000;
// The whole of docs/release-notes.md: a line added to it would never be released.
const POINTER = [
  "# Unreleased changes",
  "",
  "Each unreleased change is one file under `docs/release-notes/`, so two pull",
  "requests that each add one do not conflict. No entry goes in this page.",
  "",
  "To read the entries as one page, run this from the repository root:",
  "",
  "```sh",
  "node .github/scripts/release-notes.mts page",
  "```",
  "",
  "[Contributing](../CONTRIBUTING.md#release-notes) says how to write an entry.",
  "[Change classes](development/change-classes.md#release) says when a release",
  "removes it. The notes of each published version are on the",
  "[releases page](https://github.com/jongleberry/no-mistakes/releases).",
];

// The order here is the order on the page.
const SECTIONS = new Map([
  ["breaking", "Breaking"],
  ["checks", "Checks that can start reporting"],
  ["options", "New options"],
  ["comments", "Comments that are now read"],
  ["test-plans", "Test plans"],
  ["migration", "Migration notes"],
]);

function walk(node, visit) {
  visit(node);
  node.children?.forEach((child) => walk(child, visit));
}

// A fence with no end takes the rest of the page into its code block.
function isOpenFence(source) {
  const [first, ...rest] = source.split("\n");
  const fence = /^ {0,3}(`{3,}|~{3,})/.exec(first)?.[1];
  if (!fence) return false;
  const last = /^[\s>]*(`{3,}|~{3,})\s*$/.exec(rest.at(-1) ?? "")?.[1];
  return !last || last[0] !== fence[0] || last.length < fence.length;
}

/** Rewrites relative links, which are written from the entry's folder. */
function relink(body, target) {
  const edits = [];
  walk(fromMarkdown(body), (node) => {
    if (!["link", "image", "definition"].includes(node.type)) return;
    if (/^(?:[a-z][a-z0-9+.-]*:|#)/i.test(node.url)) return;
    const { start, end } = node.position;
    const source = body.slice(start.offset, end.offset);
    const after = source.lastIndexOf(node.type === "definition" ? "]:" : "](");
    const at = after === -1 ? -1 : source.indexOf(node.url, after);
    if (at === -1) throw new Error(`write the link to ${node.url} without escapes`);
    edits.push([start.offset + at, node.url.length, target(node.url)]);
  });
  return edits
    .sort(([left], [right]) => right - left)
    .reduce((text, [at, length, url]) => text.slice(0, at) + url + text.slice(at + length), body);
}

function parseEntry(name, text) {
  const number = ENTRY_NAME.exec(name)?.[1];
  if (!number) throw new Error("name the file <issue>-<slug>.md, in lower case");
  const match = FRONT_MATTER.exec(text.replace(/\r\n/g, "\n"));
  if (!match) throw new Error("start the file with front matter: ---, section: <id>, ---");
  const header = parse(match[1]);
  const keys = header && typeof header === "object" ? Object.keys(header) : [];
  if (keys.join() !== "section" || !SECTIONS.has(header.section)) {
    throw new Error(
      `front matter takes one field, section, one of: ${[...SECTIONS.keys()].join(", ")}`,
    );
  }
  const body = match[2].trim();
  if (!body) throw new Error("write the entry below the front matter");
  const labels = new Set();
  walk(fromMarkdown(body), (node) => {
    if (node.type === "heading" && node.depth < 3) {
      throw new Error("use ### or deeper; the page adds the section heading");
    }
    if (node.type === "code") {
      const { start, end } = node.position;
      if (isOpenFence(body.slice(start.offset, end.offset))) {
        throw new Error("close the code fence");
      }
    }
    if (node.type === "definition") labels.add(node.identifier);
  });
  return { name, number: Number(number), section: header.section, body, labels };
}

// The page holds every definition, and Markdown takes the first of a label.
function sharedLabels(entries) {
  const owners = new Map();
  const errors = [];
  for (const { name, labels } of entries) {
    for (const label of labels) {
      const owner = owners.get(label);
      if (!owner) owners.set(label, name);
      else errors.push(`${ENTRY_DIR}/${name}: rename [${label}], which ${owner} also defines`);
    }
  }
  return errors;
}

/** Parses every entry and reports all the invalid ones together. */
function parseEntries(files) {
  const entries = [];
  const errors = [];
  for (const [name, text] of files) {
    try {
      entries.push(parseEntry(name, text));
    } catch (error) {
      errors.push(`${ENTRY_DIR}/${name}: ${error.message}`);
    }
  }
  entries.sort((a, b) => a.number - b.number || (a.name < b.name ? -1 : 1));
  errors.push(...sharedLabels(entries));
  if (errors.length > 0) throw new Error(errors.sort().join("\n"));
  return entries;
}

// A leading dot marks a file that is not an entry, such as `.DS_Store`.
const isEntry = (name) => !name.startsWith(".");

function checkPage(root) {
  const path = join(root, PAGE);
  if (!existsSync(path)) return;
  const lines = readFileSync(path, "utf8").replace(/\r\n/g, "\n").trimEnd().split("\n");
  const at = lines.findIndex((line, index) => line !== POINTER[index]);
  if (at === -1 && lines.length === POINTER.length) return;
  const found =
    at === -1 ? "the pointer text is cut short" : `not the pointer text: ${lines[at] || "(empty)"}`;
  const line = (at === -1 ? lines.length : at) + 1;
  throw new Error(`${PAGE}:${line}: ${found}; add a file under ${ENTRY_DIR}/ instead`);
}

function readEntryFiles(root) {
  const dir = join(root, ENTRY_DIR);
  if (!existsSync(dir)) return [];
  return readdirSync(dir)
    .filter(isEntry)
    .map((name) => [name, readFileSync(join(dir, name), "utf8")]);
}

// An entry without a title would read as part of the titled one above it.
const hasTitle = (entry) => Number(entry.body.startsWith("###"));

function buildPage(title, entries, target) {
  const blocks = [`# ${title}`];
  for (const [id, heading] of SECTIONS) {
    const inSection = entries
      .filter((entry) => entry.section === id)
      .sort((left, right) => hasTitle(left) - hasTitle(right));
    if (inSection.length === 0) continue;
    blocks.push(`## ${heading}`, ...inSection.map((entry) => relink(entry.body, target)));
  }
  return `${blocks.join("\n\n")}\n`;
}

const fromEntryDir = (url) => posix.join(ENTRY_DIR, url);

function unreleasedPage(root) {
  checkPage(root);
  const entries = parseEntries(readEntryFiles(root));
  return buildPage("Unreleased changes", entries, (url) =>
    posix.relative("docs", fromEntryDir(url)),
  );
}

/**
 * Writes the notes of the entries that `tag` holds to `file`, then removes their
 * files. An entry added after the tag is not released, and one edited after it
 * is kept.
 */
function release(root, tag, file) {
  const git = (...args) => execFileSync("git", args, { cwd: root, encoding: "utf8" });
  git("rev-parse", "--verify", "--quiet", `refs/tags/${tag}`);
  const files = git("ls-tree", "-z", "--name-only", tag, `${ENTRY_DIR}/`)
    .split("\0")
    .filter((path) => path && isEntry(posix.basename(path)))
    .map((path) => [posix.basename(path), git("show", `${tag}:${path}`)]);
  if (files.length === 0) throw new Error(`${tag} holds no entry files under ${ENTRY_DIR}/`);
  const entries = parseEntries(files);
  const page = buildPage(
    `Changes in ${tag}`,
    entries,
    (url) => `${BLOB_URL}/${tag}/${fromEntryDir(url)}`,
  );
  // Written first: a failure here leaves every entry in place.
  writeFileSync(file, page);
  const released = new Map(files);
  const kept = [];
  for (const [name, text] of readEntryFiles(root)) {
    if (!released.has(name)) continue;
    if (text === released.get(name)) rmSync(join(root, ENTRY_DIR, name));
    else kept.push(`${ENTRY_DIR}/${name}`);
  }
  return { page, kept };
}

function sizeReport(file, page) {
  const size = [...page].length;
  const report = `wrote ${file}: ${size} characters\n`;
  if (size <= RELEASE_TEXT_LIMIT) return report;
  return `${report}over the ${RELEASE_TEXT_LIMIT} that GitHub takes in a release text: attach the file\n`;
}

function runCli(argv, root) {
  const [command, tag, file] = argv;
  if (command === "page" && argv.length === 1) return { out: unreleasedPage(root), err: "" };
  if (command === "release" && argv.length === 3) {
    const { page, kept } = release(root, tag, file);
    const err = kept.map((path) => `kept ${path}: it changed after ${tag}\n`).join("");
    return { out: sizeReport(file, page), err };
  }
  throw new Error("usage: release-notes.mts page | release <tag> <output file>");
}

if (import.meta.main) {
  try {
    const { out, err } = runCli(process.argv.slice(2), join(import.meta.dirname, "../.."));
    process.stdout.write(out);
    process.stderr.write(err);
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}

export { release, runCli, sizeReport, unreleasedPage };
