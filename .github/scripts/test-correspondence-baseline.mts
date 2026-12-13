import { execFileSync } from "node:child_process";
import { readFileSync } from "node:fs";

const BASELINE = ".test-correspondence-baseline.json";
const BASELINE_VERSION = 1;
const CHECKS = new Set([
  "inline-subject",
  "test-subject",
  "foreign-subject",
  "subject-parse-failure",
  "test-location",
  "source-location",
  "manifest-parse-failure",
  "source-parse-failure",
]);

type LegacyEntry = [string, string, string | null];
type VersionedEntry = { file: string; check: string; target: string | null };
type BaselineEntry = LegacyEntry | VersionedEntry;

function isPlainObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function legacyMessageCheck(file: string, message: string, target: string | null): string | null {
  const prefix = `${file}: `;
  if (!message.startsWith(prefix)) return null;
  const body = message.slice(prefix.length);
  switch (body) {
    case "inline test module must use its parent module":
      return "inline-subject";
    case "test must use its corresponding source module":
      return "test-subject";
    case "test has no corresponding source in its expected location":
      return "test-location";
    case "source has no corresponding test":
      return "source-location";
    case "could not parse Cargo.toml, so its crate is not checked":
      return target === "unanalyzable" ? "manifest-parse-failure" : null;
    case "could not parse Rust test correspondence source":
      return target === "unanalyzable" ? "source-parse-failure" : null;
    default:
      if (body.startsWith("test subject lives in another package; move the test to ")) {
        return "foreign-subject";
      }
      if (body.startsWith("could not analyze test subject: ") && target === "unanalyzable") {
        return "subject-parse-failure";
      }
      return null;
  }
}

function readEntries(text: string): BaselineEntry[] {
  const parsed: unknown = JSON.parse(text);
  if (Array.isArray(parsed)) {
    for (const row of parsed) {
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
    return parsed as LegacyEntry[];
  }
  if (!isPlainObject(parsed)) {
    throw new Error("test correspondence baseline must contain a versioned object or array");
  }
  for (const key of Object.keys(parsed)) {
    if (key !== "version" && key !== "entries") {
      throw new Error(`unexpected test correspondence baseline field: ${key}`);
    }
  }
  if (parsed.version !== BASELINE_VERSION) {
    throw new Error(
      `unsupported test correspondence baseline version: ${String(parsed.version)} (expected ${BASELINE_VERSION})`,
    );
  }
  if (!Array.isArray(parsed.entries)) {
    throw new Error("test correspondence baseline entries must be an array");
  }
  const entries: VersionedEntry[] = [];
  for (const row of parsed.entries) {
    if (!isPlainObject(row)) {
      throw new Error("each test correspondence baseline entry must be an object");
    }
    for (const key of Object.keys(row)) {
      if (key !== "file" && key !== "check" && key !== "target") {
        throw new Error(`unexpected test correspondence baseline entry field: ${key}`);
      }
    }
    if (
      typeof row.file !== "string" ||
      row.file.length === 0 ||
      typeof row.check !== "string" ||
      !CHECKS.has(row.check) ||
      (row.target !== undefined && row.target !== null && typeof row.target !== "string")
    ) {
      throw new Error(
        "each test correspondence baseline entry must have { file, check, target? } with a known check id",
      );
    }
    entries.push({
      file: row.file,
      check: row.check,
      target: row.target ?? null,
    });
  }
  return entries;
}

function entryKey(entry: BaselineEntry, renames: Map<string, string>): string {
  if (Array.isArray(entry)) {
    const [file, message, target] = entry;
    const nextFile = renames.get(file) ?? file;
    const nextTarget = target === null ? null : (renames.get(target) ?? target);
    const check = legacyMessageCheck(file, message, target);
    if (check !== null) {
      return JSON.stringify([nextFile, check, nextTarget]);
    }
    const nextMessage = nextFile === file ? message : message.replaceAll(file, nextFile);
    return JSON.stringify([nextFile, `legacy:${nextMessage}`, nextTarget]);
  }
  const nextFile = renames.get(entry.file) ?? entry.file;
  const nextTarget = entry.target === null ? null : (renames.get(entry.target) ?? entry.target);
  return JSON.stringify([nextFile, entry.check, nextTarget]);
}

function addedEntries(
  current: BaselineEntry[],
  previous: BaselineEntry[],
  renames: Map<string, string> = new Map(),
): BaselineEntry[] {
  const counts = new Map<string, number>();
  const empty = new Map<string, string>();
  for (const entry of previous) {
    const key = entryKey(entry, renames);
    counts.set(key, (counts.get(key) ?? 0) + 1);
  }
  const added: BaselineEntry[] = [];
  for (const entry of current) {
    const key = entryKey(entry, empty);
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

function run(base: string | undefined) {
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
    console.error(error instanceof Error ? error.message : String(error));
    process.exitCode = 1;
  }
}

export { addedEntries, readEntries, readRenames, run };
