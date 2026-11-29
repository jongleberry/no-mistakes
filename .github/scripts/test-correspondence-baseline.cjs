const { execFileSync } = require("node:child_process");
const { readFileSync } = require("node:fs");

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

function addedEntries(current, previous) {
  const counts = new Map();
  for (const entry of previous) {
    const key = JSON.stringify(entry);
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
  const added = addedEntries(current, previous);
  if (added.length) {
    throw new Error(
      `test correspondence baseline grew by ${added.length} entries\n${added.map((row) => JSON.stringify(row)).join("\n")}`,
    );
  }
}

if (require.main === module) {
  try {
    run(process.argv[2]);
  } catch (error) {
    console.error(error.message);
    process.exitCode = 1;
  }
}

module.exports = { addedEntries, readEntries };
