import { readFileSync, realpathSync } from "node:fs";
import { sep } from "node:path";

const json = (path: string) => JSON.parse(readFileSync(path, "utf8"));
const [current, release, baseline] = process.argv.slice(2);
const main = json(current);
const pinned = json(release);
const counts = json(baseline);
const rule = "postgres-catalog-counts";

function statement(key: string) {
  const match = /^(.+):([1-9]\d*)#([1-9]\d*)$/.exec(key);
  if (!match) throw new Error(`Invalid SQL object: ${key}`);
  const [, file, line] = match;
  return { file, line: Number(line) };
}

type Verdict = { file: string; span: [number, number]; rule: string; subcheck: string; status: string; advisory: boolean; residualReasons: string[] };
type RoseFile = { file: string; from: number; to: number };

const addedSegment = /^added objects: ([^;]+)(?:; |$)/;
const roseSegment = /^(.+?) rose from ([1-9]\d*) to ([1-9]\d*)(?:; |$)/;

// A growth message joins the objects of new files with one segment for each
// file that rose.
function parseGrowth(text: string): { addedObjects: string[]; roseFiles: RoseFile[] } | null {
  const addedObjects: string[] = [];
  const roseFiles: RoseFile[] = [];
  for (let rest = text; rest; ) {
    const added = addedSegment.exec(rest);
    if (added) {
      addedObjects.push(...added[1].split(", "));
      rest = rest.slice(added[0].length);
      continue;
    }
    const rose = roseSegment.exec(rest);
    if (rose) {
      roseFiles.push({ file: rose[1], from: Number(rose[2]), to: Number(rose[3]) });
      rest = rest.slice(rose[0].length);
      continue;
    }
    return null;
  }
  return addedObjects.length || roseFiles.length ? { addedObjects, roseFiles } : null;
}

const isUnrecoverable = (v: Verdict) =>
  v.residualReasons.some(reason => reason.includes("executed SQL is not statically recoverable"));

// Both binaries inspect the same checkout. Verdict spans are byte offsets
// covering the executor call, whose SQL may start several lines later.
function fileVerdicts(report: { sqlVerdicts?: Verdict[] }, file: string) {
  const path = realpathSync(file);
  if (!path.startsWith(realpathSync(".") + sep)) throw new Error(`Outside consumer: ${file}`);
  const source = readFileSync(path);
  const verdicts = (report.sqlVerdicts ?? []).filter(v => {
    if (v.file !== file || v.rule !== rule || v.subcheck !== "sql-counts" ||
        v.status !== "abstain" || !v.advisory) return false;
    const [start, end] = v.span;
    if (!Number.isSafeInteger(start) || !Number.isSafeInteger(end) ||
        start < 0 || start >= end || end > source.length) throw new Error(`Invalid SQL span in ${file}`);
    return true;
  });
  return { source, verdicts };
}

function lineMatches(source: Buffer, verdicts: Verdict[], line: number) {
  const lineAt = (offset: number) => source.toString("utf8", 0, offset).split("\n").length;
  return verdicts.filter(v => lineAt(v.span[0]) <= line && line <= lineAt(v.span[1] - 1));
}

for (const finding of main.rules) {
  if (finding.rule !== rule) continue;
  const { target, message } = finding;
  const prefix = `${target}: count increased from `;
  const growth = /^(\d+) to (\d+); (.+)$/.exec(message.slice(prefix.length));
  const parsed = growth ? parseGrowth(growth[3]) : null;
  if (!message.startsWith(prefix) || !growth || !parsed || !Object.hasOwn(counts, target))
    throw new Error(`Unrecognized catalog growth for ${target}`);
  const previous: string[] = counts[target];
  if (previous.length !== Number(growth[1]) || new Set(previous).size !== previous.length)
    throw new Error(`Ambiguous baseline for ${target}`);

  const previousByFile = new Map<string, number>();
  for (const key of previous) {
    const { file } = statement(key);
    previousByFile.set(file, (previousByFile.get(file) ?? 0) + 1);
  }

  const { addedObjects, roseFiles } = parsed;
  if (new Set(addedObjects).size !== addedObjects.length)
    throw new Error(`Duplicate SQL object for ${target}`);

  const recovered = new Set<string>();
  const addedFiles = new Set<string>();
  let explained = 0;

  for (const key of addedObjects) {
    const { file, line } = statement(key);
    if ((previousByFile.get(file) ?? 0) !== 0)
      throw new Error(`Unrecognized catalog growth for ${target}`);
    const pinnedFile = fileVerdicts(pinned, file);
    const mainFile = fileVerdicts(main, file);
    const matches = lineMatches(pinnedFile.source, pinnedFile.verdicts, line);
    const mainMatches = lineMatches(mainFile.source, mainFile.verdicts, line);
    if (matches.length !== 1 || !isUnrecoverable(matches[0]) || mainMatches.length)
      throw new Error(`Cannot prove newly resolved SQL at ${file}:${line}`);
    const identity = JSON.stringify([file, ...matches[0].span]);
    if (recovered.has(identity)) throw new Error(`Ambiguous SQL span at ${file}:${line}`);
    recovered.add(identity);
    addedFiles.add(file);
    explained += 1;
  }

  const seenRose = new Set<string>();
  for (const { file, from, to } of roseFiles) {
    if (seenRose.has(file) || addedFiles.has(file))
      throw new Error(`Duplicate SQL file for ${target}`);
    if (to <= from || previousByFile.get(file) !== from)
      throw new Error(`Unrecognized catalog growth for ${target}`);
    seenRose.add(file);
    const delta = to - from;
    const { verdicts: pinnedVerdicts } = fileVerdicts(pinned, file);
    const { verdicts: mainVerdicts } = fileVerdicts(main, file);
    const resolvedSpans = new Set<string>();
    for (const v of pinnedVerdicts) {
      if (!isUnrecoverable(v)) continue;
      if (mainVerdicts.some(m => m.span[0] < v.span[1] && v.span[0] < m.span[1])) continue;
      resolvedSpans.add(JSON.stringify([file, ...v.span]));
    }
    if (resolvedSpans.size < delta)
      throw new Error(`Cannot prove newly resolved SQL in ${file}`);
    explained += delta;
  }

  if (!explained || explained !== Number(growth[2]) - previous.length)
    throw new Error(`Unexplained catalog delta for ${target}`);
}
