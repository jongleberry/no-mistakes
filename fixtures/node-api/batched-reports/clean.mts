import { effects, rscCallers } from "../../../packages/no-mistakes/index.js";
import type { AnalyzeProjectReport } from "../../../packages/no-mistakes/index.js";

export interface TaggedReport extends AnalyzeProjectReport {
  tag: string;
}

const calls = await effects({ kind: "fetch", entry: "app/server.ts" });
calls.callSites[0]?.callee.toUpperCase();
const components = await rscCallers({ component: "app/Button.tsx" });
components.callers[0]?.file.toUpperCase();
