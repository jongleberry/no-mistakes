import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";

type Finding = { rule: string; file: string; target?: string; message: string };
type Known = { rule: string; finding: string };

// Lines move with unrelated edits, so they are not part of the identity. Lock
// keys, unresolved counts and added catalog objects are: one more of any of
// them is a new finding.
const details = /\b[0-9a-f]{32}#\d+|\b\d+ current, \d+ baselined|count increased from \d+ to \d+|#\d+@[0-9a-f]+/g;

export function identity({ rule, file, target, message }: Finding) {
  const detail = message.match(details) ?? [];
  return createHash("sha256").update(JSON.stringify([rule, file, target ?? null, detail])).digest("hex");
}

export function withoutKnown(rules: Finding[], known: Known[]) {
  const unused = [...known];
  const rest = rules.filter((finding) => {
    const index = unused.findIndex((entry) => entry.rule === finding.rule && entry.finding === identity(finding));
    if (index === -1) return true;
    unused.splice(index, 1);
    return false;
  });
  return { rest, unused };
}

if (import.meta.main) {
  const [reportPath, knownPath, outputPath] = process.argv.slice(2);
  const report = JSON.parse(readFileSync(reportPath, "utf8"));
  const { rest, unused } = withoutKnown(report.rules, JSON.parse(readFileSync(knownPath, "utf8")));
  writeFileSync(outputPath, JSON.stringify({ ...report, rules: rest }));
  const accepted = report.rules.length - rest.length;
  if (accepted) {
    console.log(`::notice::Accepted ${accepted} known finding(s). Remove the list when the consumer upgrades no-mistakes.`);
  }
  for (const { rule, finding } of unused) {
    console.log(`::notice::Known ${rule} finding ${finding.slice(0, 12)} is no longer reported. Remove it from the list.`);
  }
}
