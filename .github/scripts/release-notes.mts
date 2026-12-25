// Release note entries, one file each. See CONTRIBUTING.md#release-notes.
import { execFileSync } from "node:child_process";
import { existsSync, readdirSync, readFileSync, rmSync } from "node:fs";
import { join, posix } from "node:path";
import { fromMarkdown } from "mdast-util-from-markdown";
import { parse } from "yaml";

const ENTRY_DIR = "docs/release-notes";
const BLOB_URL = "https://github.com/jongleberry/no-mistakes/blob";
const ENTRY_NAME = /^(\d+)-[a-z0-9]+(?:-[a-z0-9]+)*\.md$/;
const FRONT_MATTER = /^---\n([\s\S]*?)\n---\n([\s\S]*)$/;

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
  walk(fromMarkdown(body), (node) => {
    if (node.type === "heading" && node.depth < 3) {
      throw new Error("use ### or deeper; the page adds the section heading");
    }
  });
  return { name, number: Number(number), section: header.section, body };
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
  if (errors.length > 0) throw new Error(errors.sort().join("\n"));
  return entries.sort((a, b) => a.number - b.number || (a.name < b.name ? -1 : 1));
}

function readEntryFiles(root) {
  const dir = join(root, ENTRY_DIR);
  if (!existsSync(dir)) return [];
  return readdirSync(dir).map((name) => [name, readFileSync(join(dir, name), "utf8")]);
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
  const entries = parseEntries(readEntryFiles(root));
  return buildPage("Unreleased changes", entries, (url) =>
    posix.relative("docs", fromEntryDir(url)),
  );
}

/**
 * Returns the page of the entries that `tag` holds and removes their files. An
 * entry added after the tag is not released, and one edited after it is kept.
 */
function release(root, tag) {
  const git = (...args) => execFileSync("git", args, { cwd: root, encoding: "utf8" });
  git("rev-parse", "--verify", "--quiet", `refs/tags/${tag}`);
  const files = git("ls-tree", "-z", "--name-only", tag, `${ENTRY_DIR}/`)
    .split("\0")
    .filter(Boolean)
    .map((path) => [posix.basename(path), git("show", `${tag}:${path}`)]);
  const entries = parseEntries(files);
  const page = buildPage(
    `Changes in ${tag}`,
    entries,
    (url) => `${BLOB_URL}/${tag}/${fromEntryDir(url)}`,
  );
  const released = new Map(files);
  const kept = [];
  for (const [name, text] of readEntryFiles(root)) {
    if (!released.has(name)) continue;
    if (text === released.get(name)) rmSync(join(root, ENTRY_DIR, name));
    else kept.push(`${ENTRY_DIR}/${name}`);
  }
  return { page, kept };
}

function runCli(argv, root) {
  const [command, tag] = argv;
  if (command === "page" && argv.length === 1) return { out: unreleasedPage(root), err: "" };
  if (command === "release" && argv.length === 2) {
    const { page, kept } = release(root, tag);
    const err = kept.map((path) => `kept ${path}: it changed after ${tag}\n`).join("");
    return { out: page, err };
  }
  throw new Error("usage: release-notes.mts page | release <tag>");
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

export { release, runCli, unreleasedPage };
