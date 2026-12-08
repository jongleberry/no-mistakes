import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";

const BASELINE = ".test-correspondence-baseline.json";

function readEntries(text) {
  const entries = JSON.parse(text);
  if (!Array.isArray(entries))
    throw new Error("test correspondence baseline must contain an array");
  for (const row of entries) {
    if (
      !Array.isArray(row) ||
      row.length !== 3 ||
      typeof row[0] !== "string" ||
      typeof row[1] !== "string" ||
      (row[2] !== null && typeof row[2] !== "string")
    ) {
      throw new Error("each test correspondence baseline entry must be [file, message, target]");
    }
  }
  return entries;
}

function renameEntry(entry: [string, string, string | null], renames: Map<string, string>) {
  const [file, message, target] = entry;
  const nextFile = renames.get(file) ?? file;
  const nextTarget = target === null ? null : (renames.get(target) ?? target);
  const nextMessage = nextFile === file ? message : message.replaceAll(file, nextFile);
  return [nextFile, nextMessage, nextTarget] as [string, string, string | null];
}

function addedEntries(
  current: [string, string, string | null][],
  previous: [string, string, string | null][],
  renames: Map<string, string> = new Map(),
) {
  const counts = new Map();
  for (const entry of previous) {
    const key = JSON.stringify(renames.size ? renameEntry(entry, renames) : entry);
    counts.set(key, (counts.get(key) ?? 0) + 1);
  }
  const added = [];
  for (const entry of current) {
    const key = JSON.stringify(entry);
    const count = counts.get(key) ?? 0;
    if (count > 0) {
      counts.set(key, count - 1);
    } else {
      added.push(entry);
    }
  }
  return added;
}

function readRenames(commit: string): Map<string, string> {
  const raw = execFileSync(
    "git",
    ["diff", "--find-renames", "--diff-filter=R", "--name-status", "-z", commit],
    { encoding: "utf8" },
  );
  const fields = raw.split("\0");
  const renames = new Map<string, string>();
  for (let i = 0; i + 2 < fields.length; i += 3) {
    if (fields[i].startsWith("R")) renames.set(fields[i + 1], fields[i + 2]);
  }
  return renames;
}

function run(base) {
  const current = readEntries(readFileSync(BASELINE, "utf8"));
  if (!base) return;
  const commit = execFileSync(
    "git",
    ["rev-parse", "--verify", "--end-of-options", `${base}^{commit}`],
    {
      encoding: "utf8",
    },
  ).trim();
  if (!execFileSync("git", ["ls-tree", commit, "--", BASELINE], { encoding: "utf8" }).trim())
    return;
  const previous = readEntries(
    execFileSync("git", ["show", `${commit}:${BASELINE}`], { encoding: "utf8" }),
  );
  const added = addedEntries(current, previous, readRenames(commit));
  if (added.length) {
    throw new Error(
      `test correspondence baseline grew by ${added.length} entries\n${added.map((row) => JSON.stringify(row)).join("\n")}`,
    );
  }
}

if (import.meta.main) {
  try {
    run(process.argv[2]);
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}

export { addedEntries, readEntries, readRenames, run };
