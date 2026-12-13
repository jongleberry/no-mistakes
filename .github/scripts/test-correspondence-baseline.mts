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
const LEGACY_EXACT_CHECKS = new Map([
  ["inline test module must use its parent module", "inline-subject"],
  ["test must use its corresponding source module", "test-subject"],
  ["test has no corresponding source in its expected location", "test-location"],
  ["source has no corresponding test", "source-location"],
]);
const LEGACY_UNANALYZABLE_CHECKS = new Map([
  ["could not parse Cargo.toml, so its crate is not checked", "manifest-parse-failure"],
  ["could not parse Rust test correspondence source", "source-parse-failure"],
]);
const ALLOWED_DOCUMENT_KEYS = new Set(["version", "entries"]);
const ALLOWED_ENTRY_KEYS = new Set(["file", "check", "target"]);

type LegacyEntry = [string, string, string | null];
type VersionedEntry = { file: string; check: string; target: string | null };
type BaselineEntry = LegacyEntry | VersionedEntry;

function isPlainObject(value: unknown): value is Record<string, unknown> {
  return typeof value === "object" && value !== null && !Array.isArray(value);
}

function assertAllowedKeys(obj: Record<string, unknown>, allowed: Set<string>, label: string) {
  for (const key of Object.keys(obj)) {
    if (!allowed.has(key)) throw new Error(`unexpected ${label} field: ${key}`);
  }
}

function legacyMessageCheck(file: string, message: string, target: string | null): string | null {
  const prefix = `${file}: `;
  if (!message.startsWith(prefix)) return null;
  const body = message.slice(prefix.length);
  const exact = LEGACY_EXACT_CHECKS.get(body);
  if (exact) return exact;
  if (target === "unanalyzable") {
    const unanalyzable = LEGACY_UNANALYZABLE_CHECKS.get(body);
    if (unanalyzable) return unanalyzable;
    if (body.startsWith("could not analyze test subject: ")) return "subject-parse-failure";
  }
  if (body.startsWith("test subject lives in another package; move the test to ")) {
    return "foreign-subject";
  }
  return null;
}

function readLegacyEntries(rows: unknown[]): LegacyEntry[] {
  for (const row of rows) {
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
  return rows as LegacyEntry[];
}

function readVersionedEntry(row: unknown): VersionedEntry {
  if (!isPlainObject(row)) {
    throw new Error("each test correspondence baseline entry must be an object");
  }
  assertAllowedKeys(row, ALLOWED_ENTRY_KEYS, "test correspondence baseline entry");
  const validTarget =
    row.target === undefined || row.target === null || typeof row.target === "string";
  if (
    typeof row.file !== "string" ||
    row.file.length === 0 ||
    typeof row.check !== "string" ||
    !CHECKS.has(row.check) ||
    !validTarget
  ) {
    throw new Error(
      "each test correspondence baseline entry must have { file, check, target? } with a known check id",
    );
  }
  return { file: row.file, check: row.check, target: row.target ?? null };
}

function readVersionedEntries(doc: Record<string, unknown>): VersionedEntry[] {
  assertAllowedKeys(doc, ALLOWED_DOCUMENT_KEYS, "test correspondence baseline");
  if (doc.version !== BASELINE_VERSION) {
    throw new Error(
      `unsupported test correspondence baseline version: ${String(doc.version)} (expected ${BASELINE_VERSION})`,
    );
  }
  if (!Array.isArray(doc.entries)) {
    throw new Error("test correspondence baseline entries must be an array");
  }
  return doc.entries.map(readVersionedEntry);
}

function readEntries(text: string): BaselineEntry[] {
  const parsed: unknown = JSON.parse(text);
  if (Array.isArray(parsed)) return readLegacyEntries(parsed);
  if (isPlainObject(parsed)) return readVersionedEntries(parsed);
  throw new Error("test correspondence baseline must contain a versioned object or array");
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
