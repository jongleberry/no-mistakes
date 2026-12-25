import {
  collectDiagnostics,
  fetches,
  playwrightCheck,
  playwrightEdges,
  playwrightRelated,
  playwrightTests,
  reactAnalyze,
  reactCheck,
  type AnalyzeProjectOptions,
  type DiagnosticsResult,
  type QueryIncompleteFile,
  type ReactAnalyzeReport,
  type ReactCheckReport,
  type ReactComponentFacts,
  type ReactViolation,
} from "../../../packages/no-mistakes/index.js";

const targets = ["app/page.tsx"];

const optional: Array<QueryIncompleteFile[] | undefined> = [
  (await fetches({ root: "web" })).incompleteFiles,
  (await playwrightCheck()).incompleteFiles,
  (await playwrightEdges()).incompleteFiles,
  (await playwrightRelated({ files: targets })).incompleteFiles,
  (await playwrightTests()).incompleteFiles,
];

const components: ReactComponentFacts[] = await reactAnalyze({ targets });
const inherited: QueryIncompleteFile[] | undefined =
  components[0].inheritedFromChildren?.incompleteFiles;
const analyzed: ReactAnalyzeReport = await reactAnalyze({ targets, includeDiagnostics: true });
const violations: ReactViolation[] = await reactCheck({ targets, assertNoFetch: true });
const checked: ReactCheckReport = await reactCheck({ targets, includeDiagnostics: true });
const always: QueryIncompleteFile[] = [...analyzed.incompleteFiles, ...checked.incompleteFiles];

declare const includeDiagnostics: boolean;
const either: ReactViolation[] | ReactCheckReport = await reactCheck({ includeDiagnostics });
// @ts-expect-error A flag that is not known statically can give either shape.
const guessed: ReactViolation[] = await reactCheck({ includeDiagnostics });

const collectedArray: DiagnosticsResult<ReactComponentFacts[]> = await collectDiagnostics(
  "reactAnalyze",
  { targets },
);
const collectedReport: DiagnosticsResult<ReactCheckReport> = await collectDiagnostics(
  "reactCheck",
  { targets, includeDiagnostics: true },
);

const batch: AnalyzeProjectOptions = {
  root: "web",
  reports: [
    { type: "reactAnalyze", targets, includeDiagnostics: true },
    { type: "reactCheck", targets, assertNoFetch: true, includeDiagnostics: true },
  ],
};

void [optional, inherited, violations, always, either, guessed, collectedArray];
void [collectedReport, batch];
