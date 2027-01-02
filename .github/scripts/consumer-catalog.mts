import { readFileSync, realpathSync } from "node:fs";
import { isDeepStrictEqual } from "node:util";
import { conditionalStatements, sqlOrigin } from "./consumer-sql-origin.mts";
import { sep } from "node:path";

const json = (path: string) => JSON.parse(readFileSync(path, "utf8"));
const [current, release, baseline] = process.argv.slice(2);
const main = json(current);
const pinned = json(release);
const counts = json(baseline);
const rule = "postgres-catalog-counts";

function statement(key: string) {
  const match = /^(.+):([1-9]\d*)#([1-9]\d*)(?:@[0-9a-f]+)?$/.exec(key);
  if (!match) throw new Error(`Invalid SQL object: ${key}`);
  const [, file, line] = match;
  return { file, line: Number(line) };
}

type Verdict = { profile?: object; evidence?: string; file: string; span: [number, number]; rule: string; subcheck: string; status: string; advisory: boolean; residualReasons: string[] };

// A growth message joins the objects known to be added (new files and files
// matched by hash) with one segment for each other file that rose. The
// explanation holds a ";", so match whole segments.
const segments = [
  /^added objects: ([^;]+)(?:; |$)/,
  /^.+? rose from \d+ to \d+ \(not in the baseline: ([^;]+); a new statement can also be at another line, usually just above\)(?:; |$)/,
];

function listed(text: string) {
  const keys: string[] = [];
  for (let rest = text; rest; ) {
    const match = segments.map(pattern => pattern.exec(rest)).find(found => found !== null);
    if (!match) return [];
    keys.push(...match[1].split(", "));
    rest = rest.slice(match[0].length);
  }
  return keys;
}

// Both binaries inspect the same checkout. Verdict spans are byte offsets
// covering the executor call, whose SQL may start several lines later.
function unresolved(report: { sqlVerdicts?: Verdict[] }, file: string, line: number, trace: boolean) {
  const path = realpathSync(file);
  if (!path.startsWith(realpathSync(".") + sep)) throw new Error(`Outside consumer: ${file}`);
  const source = readFileSync(path);
  return (report.sqlVerdicts ?? []).filter(v => {
    if (v.file !== file || v.rule !== rule || v.subcheck !== "sql-counts" ||
        v.status !== "abstain" || !v.advisory) return false;
    const [start, end] = v.span;
    if (!Number.isSafeInteger(start) || !Number.isSafeInteger(end) ||
        start < 0 || start >= end || end > source.length) throw new Error(`Invalid SQL span in ${file}`);
    const lineAt = (offset: number) => source.toString("utf8", 0, offset).split("\n").length;
    if (lineAt(start) <= line && line <= lineAt(end - 1)) return true;
    if (!trace || !v.profile || sqlOrigin(source, v.span) !== line) return false;
    if (report === main) return true;
    const sameCall = (main.sqlVerdicts ?? []).filter((other: Verdict) =>
      other.file === file && isDeepStrictEqual(other.span, v.span));
    if (sameCall.some((other: Verdict) => other.rule === rule) ||
        !sameCall.some((other: Verdict) => !other.advisory && other.status === "proven-clear" &&
          other.evidence === "exhaustive-union" && isDeepStrictEqual(other.profile, v.profile)))
      throw new Error(`Missing resolution evidence at ${file}:${line}`);
    return true;
  });
}

// A release can read a call completely and still leave out one arm of the
// conditional that picks its statement. Nothing abstained, so prove the growth
// from the source: the call executes that arm, and the arm has the counted shape.
function missedArm(file: string, line: number, target: string) {
  const at = (report: { sqlVerdicts?: Verdict[] }) => (report.sqlVerdicts ?? []).filter(v => v.file === file);
  const resolved = (report: { sqlVerdicts?: Verdict[] }, span: [number, number]) => {
    const verdicts = at(report).filter(v => isDeepStrictEqual(v.span, span));
    return verdicts.some(v => !v.advisory && v.status === "proven-clear" && v.evidence === "exhaustive-union") &&
      !verdicts.some(v => v.rule === rule);
  };
  const source = readFileSync(realpathSync(file));
  const shape = new RegExp(`\\b${target.replace(/[^\w]/g, "\\$&")}\\b`, "i");
  const spans = new Map(at(pinned).map(v => [v.span.join(":"), v.span]));
  return [...spans.values()].filter(span => resolved(pinned, span) && resolved(main, span) &&
    conditionalStatements(source, span).filter(arm => arm.line === line && shape.test(arm.sql)).length === 1);
}

for (const finding of main.rules) {
  if (!(finding.affectedRules ?? [finding.rule]).includes(rule)) continue;
  if (finding.affectedRules) throw new Error("An unreadable query cannot prove catalog growth");
  const { target, message } = finding;
  const prefix = `${target}: count increased from `;
  const growth = /^(\d+) to (\d+); (.+)$/.exec(message.slice(prefix.length));
  const additions = growth ? listed(growth[3]) : [];
  if (!message.startsWith(prefix) || !growth || !additions.length || !Object.hasOwn(counts, target))
    throw new Error(`Unrecognized catalog growth for ${target}`);
  const previous: string[] = counts[target];
  if (previous.length !== Number(growth[1]) || new Set(previous).size !== previous.length)
    throw new Error(`Ambiguous baseline for ${target}`);

  // The pinned check passed, so its count equals the baseline. Old lines may
  // have moved and newly recovered calls can renumber every later object.
  // Bound unchanged objects by file, and prove the entire delta by call span.
  const available = new Map<string, number>();
  for (const key of previous) {
    const { file } = statement(key);
    available.set(file, (available.get(file) ?? 0) + 1);
  }
  if (new Set(additions).size !== additions.length) throw new Error(`Duplicate SQL object for ${target}`);
  const recovered = new Set<string>();
  for (const key of additions) {
    const { file, line } = statement(key);
    // Trace only hashed additions in files with no prior objects for this shape.
    const trace = !available.has(file) && /@[0-9a-f]+$/.test(key);
    const matches = unresolved(pinned, file, line, trace);
    const budget = available.get(file) ?? 0;
    if (!matches.length && budget > 0) {
      available.set(file, budget - 1);
      continue;
    }
    const arms = matches.length || !/@[0-9a-f]+$/.test(key) ? [] : missedArm(file, line, target);
    if (arms.length === 1) {
      const identity = JSON.stringify([file, ...arms[0], line]);
      if (recovered.has(identity)) throw new Error(`Ambiguous SQL span at ${file}:${line}`);
      recovered.add(identity);
      continue;
    }
    if (matches.length !== 1 ||
        !matches[0].residualReasons.some(reason => reason.includes("executed SQL is not statically recoverable")) ||
        unresolved(main, file, line, trace).length)
      throw new Error(`Cannot prove newly resolved SQL at ${file}:${line}`);
    const identity = JSON.stringify([file, ...matches[0].span]);
    if (recovered.has(identity)) throw new Error(`Ambiguous SQL span at ${file}:${line}`);
    recovered.add(identity);
  }
  if (!recovered.size || recovered.size !== Number(growth[2]) - previous.length)
    throw new Error(`Unexplained catalog delta for ${target}`);
}
