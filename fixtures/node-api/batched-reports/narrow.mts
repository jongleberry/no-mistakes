import { analyzeProject } from "../../../packages/no-mistakes/index.js";

const { reports } = await analyzeProject({
  reports: [
    { type: "effects", kind: "fetch", entry: "app/server.ts" },
    { type: "rscCallers", component: "app/Button.tsx" },
    { type: "check" },
  ],
});

for (const report of reports) {
  if (report.type === "effects") report.result.callSites[0]?.callee.toUpperCase();
  if (report.type === "rscCallers") report.result.callers[0]?.file.toUpperCase();
  if (report.type === "check") {
    // @ts-expect-error A check report does not expose the effects payload.
    report.result.callSites;
  }
}
