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
// GitHub notifies the account that a release text names outside code. A URL is
// matched first, so that an @ inside one is left alone.
const URL_OR_MENTION =
  /(https?:\/\/[^\s<>]+)|(?<![\w./\\`])@[A-Za-z0-9][\w-]*(?:\/[\w-]+(?:\.[\w-]+)*)?/g;
const FOOTER = /^(?:\u{1F916}|https:\/\/claude\.ai\/code\/|co-authored-by:|claude-session:)/iu;
// An element of one of these, left open, takes in what follows it in the release.
// No HTML parser is among the dependencies, so tags are matched only in what the
// Markdown parser read as HTML.
const BLOCK_TAGS = new Set(
  (
    "address article aside blockquote body caption center colgroup dd details dialog dir div " +
    "dl dt fieldset figcaption figure footer form frameset h1 h2 h3 h4 h5 h6 head header html " +
    "iframe legend li main menu nav noframes ol optgroup option p pre script section style " +
    "summary table tbody td textarea tfoot th thead title tr ul"
  ).split(" "),
);
// Blocks that tools append after the description.
const APPENDIX = /^<details[^>]*>\s*<summary>\s*(?:Provenance|Shepherd Journal)\b/i;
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

// A fence with no end takes the rest of the description into its code block.
function isOpenFence(source) {
  const [first, ...rest] = source.split("\n");
  const fence = /^ {0,3}(`{3,}|~{3,})/.exec(first)?.[1];
  if (!fence) return false;
  const last = /^[\s>]*(`{3,}|~{3,})\s*$/.exec(rest.at(-1) ?? "")?.[1];
  return !last || last[0] !== fence[0] || last.length < fence.length;
}

// One scan from start to end, on what the parser read as HTML. A replacement
// pass can join the text around a comment into a new one.
function withoutComments(html) {
  let kept = "";
  let at = 0;
  for (let open = html.indexOf("<!--"); open !== -1; open = html.indexOf("<!--", at)) {
    const close = html.indexOf("-->", open + 4);
    if (close === -1) throw new Error("close the HTML comment");
    kept += html.slice(at, open);
    at = close + 3;
  }
  return kept + html.slice(at);
}

const isNone = (nodes, source) =>
  nodes.length === 1 &&
  /^none(?:\.(?:\s[\s\S]*)?)?$/i.test(source(nodes[0]).trim()) &&
  !source(nodes[0]).split("\n").some((line) => SECTION_LINE.test(line));

function endsSection(node, kept, source) {
  if (node.type === "thematicBreak") return true;
  if (node.type === "heading") {
    if (node.depth > 2) return false;
    if (source(node).startsWith("#")) return true;
    const line = node.position.end.line;
    throw new Error(
      `line ${line}: "---" or "===" under text makes it a heading, which ends the section; put a blank line before it`,
    );
  }
  if (node.type === "paragraph") return FOOTER.test(source(node));
  if (node.type !== "html" || !/^<details\b/i.test(node.value)) return false;
  return APPENDIX.test(node.value) || isNone(kept, source);
}

// What follows the section is not published. Only the footer and appended
// <details> blocks may be there, so that nothing is left out without a word.
function refuseUnpublished(nodes) {
  let open = 0;
  // Counts the <details> tags and returns the text outside every such block.
  const outsideDetails = (html) => {
    let outside = "";
    let at = 0;
    for (const tag of html.matchAll(/<(\/?)details\b[^>]*>/gi)) {
      if (open === 0) outside += html.slice(at, tag.index);
      open = tag[1] ? Math.max(open - 1, 0) : open + 1;
      at = tag.index + tag[0].length;
    }
    return open === 0 ? outside + html.slice(at) : outside;
  };
  for (const node of nodes) {
    const appended = open > 0;
    let outside = "";
    walk(node, (child) => {
      if (child.type === "html") outside += outsideDetails(withoutComments(child.value));
    });
    const allowed =
      appended ||
      node.type === "thematicBreak" ||
      node.type === "definition" ||
      (node.type === "paragraph" && FOOTER.test(textOf(node))) ||
      (node.type === "html" && outside.trim() === "");
    if (!allowed) {
      throw new Error(
        `line ${node.position.start.line}: not published, because only the footer and an appended <details> may follow the entries; move it into an entry or above "## Release note"`,
      );
    }
  }
  if (open > 0) throw new Error("close the appended <details>");
}

const isReleaseNote = (node) =>
  node.type === "heading" &&
  node.depth === 2 &&
  textOf(node).trim().toLowerCase() === "release note";

/** The blocks of the section, up to the next section or the footer. */
function sectionNodes(tree, source) {
  const starts = tree.children.filter(isReleaseNote);
  if (starts.length === 0) {
    throw new Error('no "## Release note" section; add one with "None." or an entry');
  }
  if (starts.length > 1) throw new Error('two "## Release note" sections; keep one');
  const after = tree.children.slice(tree.children.indexOf(starts[0]) + 1);
  const kept = [];
  for (const [index, node] of after.entries()) {
    if (endsSection(node, kept, source)) {
      refuseUnpublished(after.slice(index));
      break;
    }
    const comment = node.type === "html" && node.value.startsWith("<!--");
    if (!comment || withoutComments(node.value).trim() !== "") kept.push(node);
  }
  return kept;
}

function refuseOpenTags(nodes) {
  const open = [];
  for (const root of nodes) {
    walk(root, (node) => {
      if (node.type !== "html") return;
      const html = withoutComments(node.value);
      const tags = html.matchAll(/<(\/?)([a-z][a-z0-9-]*)(?:"[^"]*"|'[^']*'|[^"'<>])*>/gi);
      for (const tag of tags) {
        const name = tag[2].toLowerCase();
        if (!BLOCK_TAGS.has(name)) continue;
        const line = node.position.start.line + html.slice(0, tag.index).split("\n").length - 1;
        if (!tag[1]) open.push({ name, line });
        else {
          const at = open.findLastIndex((other) => other.name === name);
          if (at !== -1) open.splice(at, 1);
        }
      }
    });
  }
  if (open.length > 0) {
    const [{ name, line }] = open;
    throw new Error(`line ${line}: close the <${name}> tag, or write it as code`);
  }
}

/** Splits the section at its "Section:" lines. */
function groupBySection(nodes, source) {
  const groups = [];
  const known = [...SECTIONS.keys()].join(", ");
  for (const node of nodes) {
    const lines = node.type === "paragraph" ? source(node).split("\n") : [];
    const miswritten = lines.find(
      (line) => SECTION_LINE.test(line) && !line.startsWith("Section:"),
    );
    if (miswritten) throw new Error(`write "Section:" with a capital S, not "${miswritten}"`);
    if (lines.slice(1).some((line) => line.startsWith("Section:"))) {
      throw new Error('put a blank line before each "Section:" line');
    }
    if (!lines[0]?.startsWith("Section:")) {
      if (groups.length === 0) {
        throw new Error(`start with a "Section:" line, one of: ${known}; or write only "None."`);
      }
      groups.at(-1).nodes.push(node);
      continue;
    }
    const section = lines[0].slice("Section:".length).trim();
    if (!SECTIONS.has(section)) {
      throw new Error(`unknown "${lines[0].trim()}"; use one of: ${known}`);
    }
    if (lines.length > 1) throw new Error(`follow "Section: ${section}" with a ### title`);
    groups.push({ section, nodes: [] });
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
  refuseOpenTags(nodes);
  for (const root of nodes) {
    walk(root, (node) => {
      if (node.type === "code" && isOpenFence(source(node))) {
        throw new Error("close the code fence");
      }
      if (node.type === "heading" && node.depth === 3 && node.children.length > 0) {
        const at = node.children.at(-1).position.end.offset;
        edits.push([at, at, ` (#${number})`]);
      }
      if (node.type === "definition") return void replace(node, "");
      if (node.type === "linkReference" || node.type === "imageReference") {
        const url = pin(fullUrl(definitions.get(node.identifier)));
        const label =
          node.type === "imageReference"
            ? `![${node.alt}]`
            : `[${node.children.map(source).join("")}]`;
        replace(node, `${label}(<${url}>)`);
        return false;
      }
      if (node.type === "link" || node.type === "image") fullUrl(node.url);
      if (node.type === "link" && node.children.length > 0) {
        // Only the destination: the children are visited for themselves.
        const [at, end] = [node.children.at(-1).position.end.offset, node.position.end.offset];
        edits.push([at, end, pin(body.slice(at, end))]);
      } else if (node.type === "html") {
        replace(node, pin(withoutComments(source(node))));
      } else if (node.type === "text") {
        const quote = (match, url) => url ?? `\`${match}\``;
        replace(node, pin(source(node)).replace(URL_OR_MENTION, quote));
      } else if (node.type === "link" || node.type === "image") {
        replace(node, pin(source(node)));
      }
    });
  }
  const text = edits
    .sort(([a], [b]) => b - a)
    .reduce(
      (text, [start, end, value]) => text.slice(0, start - from) + value + text.slice(end - from),
      body.slice(from, to),
    )
    .trim();
  // Text on both sides of a removed comment can spell a new one.
  walk(fromMarkdown(text), (node) => {
    if (node.type === "html" && node.value.includes("<!--")) {
      throw new Error("remove the <!-- that is left when the comments are taken out");
    }
  });
  return text;
}

/**
 * The entries of one pull request: none when its section says "None.", and null
 * for a bot's pull request without a section.
 */
function parseNote({ body: description, bot }, number, tag) {
  const body = description.replace(/\r\n?/g, "\n");
  const tree = fromMarkdown(body);
  const source = (node) => body.slice(node.position.start.offset, node.position.end.offset);
  if (bot && !tree.children.some(isReleaseNote)) return null;
  const nodes = sectionNodes(tree, source);
  if (nodes.length === 0) {
    throw new Error('the "## Release note" section is empty; write "None." or an entry');
  }
  if (isNone(nodes, source)) return [];
  const definitions = new Map();
  walk(tree, (node) => {
    if (node.type === "definition" && !definitions.has(node.identifier)) {
      definitions.set(node.identifier, node.url);
    }
  });
  return groupBySection(nodes, source).map(({ section, nodes }) => ({
    section,
    text: render(nodes, { body, definitions, number, tag }),
  }));
}

/** Pull request numbers from `git log --format=%h%x09%s`, oldest first. */
function pullNumbers(log) {
  const numbers = [];
  const unnumbered = [];
  for (const line of log.split("\n").filter(Boolean)) {
    const [hash, subject] = line.split("\t");
    if (subject.startsWith("chore(release): ")) continue;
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
    log: (range) =>
      run("git", ["log", "--reverse", "--format=%h%x09%s", range, "--"], options),
    description: (number) => {
      const fields = '{body: (.body // ""), bot: (.user.type == "Bot")}';
      const args = ["api", `repos/${REPO}/pulls/${number}`, "--jq", fields];
      return JSON.parse(run("gh", args, options));
    },
  };
}

function versionTag(version) {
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
  const { numbers, unnumbered } = pullNumbers(source.log(range));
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

export { gitHubSource, releaseNotes };
