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
  const [, file, line, ordinal] = match;
  return { file, line: Number(line), identity: `${file}#${ordinal}` };
}

type Verdict = { file: string; span: [number, number]; rule: string; subcheck: string; status: string; advisory: boolean; residualReasons: string[] };

// Both binaries inspect the same checkout. Verdict spans are byte offsets
// covering the executor call, whose SQL may start several lines later.
function unresolved(report: { sqlVerdicts?: Verdict[] }, file: string, line: number) {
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
    return lineAt(start) <= line && line <= lineAt(end - 1);
  });
}

for (const finding of main.rules) {
  if (finding.rule !== rule) continue;
  const { target, message } = finding;
  const prefix = `${target}: count increased from `;
  const growth = /^(\d+) to (\d+); added objects: (.+)$/.exec(message.slice(prefix.length));
  if (!message.startsWith(prefix) || !growth || !Object.hasOwn(counts, target))
    throw new Error(`Unrecognized catalog growth for ${target}`);
  const previous = counts[target].map((key: string) => statement(key).identity);
  const remaining = new Set(previous);
  if (remaining.size !== Number(growth[1]) || remaining.size !== previous.length)
    throw new Error(`Ambiguous baseline for ${target}`);
  const additions = growth[3].split(", ").map(statement);
  const seen = new Set<string>();
  let added = 0;
  for (const { identity, file, line } of additions) {
    if (seen.has(identity)) throw new Error(`Duplicate SQL object: ${identity}`);
    seen.add(identity);
    if (remaining.delete(identity)) continue;
    const matches = unresolved(pinned, file, line);
    if (matches.length !== 1 ||
        !matches[0].residualReasons.some(reason => reason.includes("executed SQL is not statically recoverable")) ||
        unresolved(main, file, line).length)
      throw new Error(`Cannot prove newly resolved SQL at ${file}:${line}`);
    added++;
  }
  if (!added || added !== Number(growth[2]) - previous.length)
    throw new Error(`Unexplained catalog delta for ${target}`);
}
