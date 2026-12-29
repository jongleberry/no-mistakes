// Release notes, read from the "Release note" section of each merged pull
// request's description. See CONTRIBUTING.md#release-notes.
import { execFileSync } from "node:child_process";
import { writeFileSync } from "node:fs";
import { join } from "node:path";
import { parseArgs } from "node:util";
import { fromMarkdown } from "mdast-util-from-markdown";

const REPO = "jongleberry/no-mistakes";
const MAIN_URL = new RegExp(`https://github\\.com/${REPO}/(blob|tree)/main/`, "g");
const SECTION_LINE = /^section:/i;
const FOOTER = /^(?:\u{1F916}|https:\/\/claude\.ai\/code\/|co-authored-by:|claude-session:)/iu;
// GitHub notifies the account that a release text names outside code. A URL is
// matched first, so that an @ inside one is left alone.
const URL_OR_MENTION =
  /(https?:\/\/[^\s<>]+)|(?<![\w./\\`])@[A-Za-z0-9][\w-]*(?:\/[\w-]+(?:\.[\w-]+)*)?/g;
// The version commit. Any other release chore is a pull request with a note.
const VERSION_COMMIT = /^chore\(release\): (?:eslint-plugin-no-mistakes-)?v\d+\.\d+\.\d+(?: \(#\d+\))?$/;
// GitHub refuses a longer release text.
const RELEASE_TEXT_LIMIT = 125_000;
const USAGE =
  "usage: release-notes.mts <previous version> <new version> <output file> [--until <commit>]";

// The order here is the order in the file.
const SECTIONS = new Map([
  ["breaking", "Breaking"],
  ["checks", "Checks that can start reporting"],
  ["options", "New options"],
  ["comments", "Comments that are now read"],
  ["test-plans", "Test plans"],
  ["migration", "Migration notes"],
]);

const textOf = (node) => node.value ?? node.children?.map(textOf).join("") ?? "";

function walk(node, visit) {
  if (visit(node) !== false) node.children?.forEach((child) => walk(child, visit));
}

// The source lines of a block. A "Section:" or footer line under a list, a quote
// or a table is part of that block, so every block but code is searched.
const linesOf = (node, source) => (node.type === "code" ? [] : source(node).split("\n"));

const isReleaseNote = (node) =>
  node.type === "heading" &&
  node.depth === 2 &&
  textOf(node).trim().toLowerCase() === "release note";

function endsSection(node, source) {
  if (node.type === "thematicBreak") return true;
  if (node.type === "html") return /^<details\b/i.test(node.value);
  if (node.type === "heading") {
    if (node.depth > 2) return false;
    if (source(node).startsWith("#")) return true;
    const line = node.position.end.line;
    throw new Error(
      `line ${line}: "---" or "===" under text makes it a heading, which ends the section; put a blank line before it`,
    );
  }
  return node.type !== "code" && FOOTER.test(source(node));
}

// An entry written after the end would be left out without a word.
function refuseLateEntry(nodes, source) {
  for (const node of nodes) {
    const at = linesOf(node, source).findIndex((line) => SECTION_LINE.test(line));
    if (at !== -1) {
      throw new Error(
        `line ${node.position.start.line + at}: a "Section:" line after the end of the section, which ends at a "##" heading, a "---", the footer or a <details>`,
      );
    }
  }
}

/** The blocks of the section, up to its end. */
function sectionNodes(tree, source) {
  const starts = tree.children.filter(isReleaseNote);
  if (starts.length === 0) {
    throw new Error('no "## Release note" section; add one with "None." or an entry');
  }
  if (starts.length > 1) throw new Error('two "## Release note" sections; keep one');
  const after = tree.children.slice(tree.children.indexOf(starts[0]) + 1);
  const end = after.findIndex((node) => endsSection(node, source));
  if (end === -1) return after;
  refuseLateEntry(after.slice(end), source);
  return after.slice(0, end);
}

/** Stops for what the section cannot hold. */
function checkBlocks(nodes, source) {
  for (const node of nodes) {
    walk(node, (child) => {
      if (child.type !== "html") return;
      throw new Error(
        `line ${child.position.start.line}: HTML is not published; write it as Markdown, or put it above the section`,
      );
    });
    // A fence with no end takes in whatever is written after it.
    if (node.type === "code" && fromMarkdown(`${source(node)}\nafter`).children.length === 1) {
      throw new Error(`line ${node.position.start.line}: close the code fence`);
    }
    for (const [index, line] of linesOf(node, source).entries()) {
      if (!SECTION_LINE.test(line) && !FOOTER.test(line)) continue;
      const at = `line ${node.position.start.line + index}`;
      if (SECTION_LINE.test(line) && !line.startsWith("Section:")) {
        throw new Error(`${at}: write "Section:" with a capital S, not "${line}"`);
      }
      if (index > 0) throw new Error(`${at}: put a blank line before "${line}"`);
    }
  }
}

/** Splits the section at its "Section:" lines. */
function groupBySection(nodes, source) {
  const groups = [];
  const known = [...SECTIONS.keys()].join(", ");
  for (const node of nodes) {
    const lines = node.type === "paragraph" ? source(node).split("\n") : [];
    if (!lines[0]?.startsWith("Section:")) {
      if (groups.length === 0) {
        throw new Error(`start with a "Section:" line, one of: ${known}; or write only "None."`);
      }
      groups.at(-1).nodes.push(node);
      continue;
    }
    const label = lines[0].slice("Section:".length).trim();
    const channel = /^(eslint|rust) /.exec(label)?.[1];
    const section = channel ? label.slice(channel.length + 1) : label;
    if (!SECTIONS.has(section)) {
      throw new Error(`unknown "${lines[0].trim()}"; use one of: ${known}`);
    }
    if (lines.length > 1) throw new Error(`follow "Section: ${section}" with a ### title`);
    groups.push({ channel, section, nodes: [] });
  }
  for (const { section, nodes } of groups) {
    const [title] = nodes;
    if (title?.type !== "heading" || title.depth !== 3 || !textOf(title).trim()) {
      throw new Error(`follow "Section: ${section}" with a ### title`);
    }
  }
  return groups;
}

/** One entry's Markdown, numbered and with links that hold in a release. */
function render(nodes, { body, definitions, number, tag }) {
  const from = nodes[0].position.start.offset;
  const to = nodes.at(-1).position.end.offset;
  const edits = [];
  const replace = (node, text) =>
    edits.push([node.position.start.offset, node.position.end.offset, text]);
  const source = (node) => body.slice(node.position.start.offset, node.position.end.offset);
  const pin = (text) => text.replace(MAIN_URL, `https://github.com/${REPO}/$1/${tag}/`);
  const fullUrl = (url) => {
    if (!/^(?:https?|mailto):/i.test(url)) throw new Error(`use a full URL for the link to ${url}`);
    return url;
  };
  // Only what follows a link's text is replaced: the text is visited for itself.
  const retarget = (node, destination) => {
    const at = node.children.at(-1).position.end.offset;
    edits.push([at, node.position.end.offset, destination]);
  };
  for (const root of nodes) {
    walk(root, (node) => {
      if (node.type === "heading" && node.depth === 3 && node.children.length > 0) {
        const at = node.children.at(-1).position.end.offset;
        edits.push([at, at, ` (#${number})`]);
      }
      if (node.type === "definition") return void replace(node, "");
      if (node.type === "linkReference" || node.type === "imageReference") {
        const url = `(<${pin(fullUrl(definitions.get(node.identifier)))}>)`;
        // An image and a link without text have nothing inside to visit.
        if (node.children?.length > 0) retarget(node, `]${url}`);
        else replace(node, `${node.type === "imageReference" ? `![${node.alt}]` : "[]"}${url}`);
      } else if (node.type === "link" || node.type === "image") {
        fullUrl(node.url);
        if (node.type === "link" && node.children.length > 0) {
          const at = node.children.at(-1).position.end.offset;
          retarget(node, pin(body.slice(at, node.position.end.offset)));
        } else replace(node, pin(source(node)));
      } else if (node.type === "text") {
        const quote = (match, url) => url ?? `\`${match}\``;
        replace(node, pin(source(node)).replace(URL_OR_MENTION, quote));
      }
    });
  }
  return edits
    .sort(([a], [b]) => b - a)
    .reduce(
      (text, [start, end, value]) => text.slice(0, start - from) + value + text.slice(end - from),
      body.slice(from, to),
    )
    .trim();
}

/**
 * The entries of one pull request: none when its section says "None.", and null
 * for a bot's pull request without a section. When tag is null, entries from
 * every channel are validated.
 */
function parseNote({ body: description, bot }, number, tag = null) {
  const body = description.replace(/\r\n?/g, "\n");
  const tree = fromMarkdown(body);
  const source = (node) => body.slice(node.position.start.offset, node.position.end.offset);
  if (bot && !tree.children.some(isReleaseNote)) return null;
  const nodes = sectionNodes(tree, source);
  if (nodes.length === 0) {
    throw new Error('the "## Release note" section is empty; write "None." or an entry');
  }
  checkBlocks(nodes, source);
  if (nodes.length === 1 && /^none(?:\.(?:\s[\s\S]*)?)?$/i.test(source(nodes[0]).trim())) {
    return [];
  }
  const definitions = new Map();
  walk(tree, (node) => {
    if (node.type === "definition" && !definitions.has(node.identifier)) {
      definitions.set(node.identifier, node.url);
    }
  });
  const groups = groupBySection(nodes, source);
  const channel = tag === null ? null : tag.startsWith("eslint-") ? "eslint" : "rust";
  return groups
    .filter((entry) => !channel || !entry.channel || entry.channel === channel)
    .map(({ section, nodes }) => ({
      section,
      text: render(nodes, { body, definitions, number, tag: tag ?? "main" }),
    }));
}

/** Pull request numbers from `git log --format=%h%x09%s`, oldest first. */
function pullNumbers(log) {
  const numbers = [];
  const unnumbered = [];
  for (const line of log.split("\n").filter(Boolean)) {
    const [hash, subject] = line.split("\t");
    if (VERSION_COMMIT.test(subject)) continue;
    const number = /\(#(\d+)\)$/.exec(subject)?.[1];
    if (number) numbers.push(Number(number));
    else unnumbered.push(`${hash} ${subject}`);
  }
  return { numbers, unnumbered };
}

/** Reads the history with git and the descriptions with gh, without a shell. */
function gitHubSource(root, run = execFileSync) {
  // stderr is captured, not inherited: it reaches the error only when a call fails.
  const options = { cwd: root, encoding: "utf8", maxBuffer: 64 * 1024 * 1024, stdio: "pipe" };
  return {
    log: (range, plugin = false) => {
      const path = "packages/eslint-plugin-no-mistakes";
      const scope = plugin ? path : `:(exclude)${path}`;
      return run("git", ["log", "--reverse", "--format=%h%x09%s", range, "--", scope], options);
    },
    description: (number) => {
      const fields = '{body: (.body // ""), bot: (.user.type == "Bot")}';
      const args = ["api", `repos/${REPO}/pulls/${number}`, "--jq", fields];
      return JSON.parse(run("gh", args, { ...options, timeout: 60_000 }));
    },
  };
}

function versionTag(version) {
  if (/^eslint-plugin-no-mistakes-v\d+\.\d+\.\d+$/.test(version)) return version;
  if (!/^v?\d+\.\d+\.\d+$/.test(version)) throw new Error(`not a version: ${version}\n${USAGE}`);
  return version.startsWith("v") ? version : `v${version}`;
}

/** Writes the notes file and returns what to print. */
function releaseNotes(argv, source) {
  const { values, positionals } = parseArgs({
    args: argv,
    options: { until: { type: "string" } },
    allowPositionals: true,
  });
  if (positionals.length !== 3) throw new Error(USAGE);
  const [previous, tag] = positionals.slice(0, 2).map(versionTag);
  if (values.until?.startsWith("-")) throw new Error(`not a commit: ${values.until}`);
  const range = `refs/tags/${previous}..${values.until ?? `refs/tags/${tag}`}`;
  const { numbers, unnumbered } = pullNumbers(source.log(range, tag.startsWith("eslint-")));
  if (numbers.length === 0) throw new Error(`no pull request merged in ${range}`);
  const entries = [];
  const errors = [];
  const bots = [];
  for (const number of numbers) {
    // Outside the try: a read that fails stops the run, not only this note.
    const description = source.description(number);
    try {
      const notes = parseNote(description, number, tag);
      if (notes) entries.push(...notes);
      else bots.push(`#${number}: a bot's pull request without a section, counted as None\n`);
    } catch (error) {
      errors.push(`#${number}: ${error.message}`);
    }
  }
  if (errors.length > 0) {
    const fix = "Edit the description of each pull request named above, then run this again.";
    throw new Error([...errors, fix].join("\n"));
  }
  const blocks = [];
  for (const [id, heading] of SECTIONS) {
    const texts = entries.filter((entry) => entry.section === id).map((entry) => entry.text);
    if (texts.length > 0) blocks.push(`## ${heading}`, ...texts);
  }
  const page = blocks.length > 0 ? `${blocks.join("\n\n")}\n` : "";
  const file = positionals[2];
  writeFileSync(file, page);
  const size = [...page].length;
  let out = `wrote ${file}: ${size} characters (entries: ${entries.length}, pull requests: ${numbers.length})\n`;
  if (size > RELEASE_TEXT_LIMIT) {
    out += `over the ${RELEASE_TEXT_LIMIT} that GitHub takes in a release text: attach the file\n`;
  }
  const missing = unnumbered.map((commit) => `no pull request number, so no note: ${commit}\n`);
  const err = [...missing, ...bots].join("");
  return { out, err };
}

if (import.meta.main) {
  try {
    const source = gitHubSource(join(import.meta.dirname, "../.."));
    const { out, err } = releaseNotes(process.argv.slice(2), source);
    process.stdout.write(out);
    process.stderr.write(err);
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}

export { gitHubSource, parseNote, releaseNotes };
