import { check, impactedChecks, writeCheckBaseline } from "../../../packages/no-mistakes/index";

const selection = { root: ".", files: ["sample.test.ts"] };
export const partial = () => check(selection);
// @ts-expect-error A partial check cannot update a project baseline.
export const invalid = () => writeCheckBaseline(selection);

export async function warningLines() {
  const report = await impactedChecks({ changedFiles: selection.files });
  return report.warnings.map((warning) => warning.line);
}
