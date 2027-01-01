import type { CompactJsonVersion, CompactTestPlan } from "./compact-json-types";
import type { SerdeSnakeCase } from "./serde-snake-case-types";
import type { ImpactEdgeDetail, TestPlan } from "./test-types";

/** A saved plan: a file path or the document, never both. */
export type SavedPlanInput =
  | { plan?: string; planJson?: never }
  | { plan?: never; planJson?: SavedTestPlan | SnakeCaseSavedTestPlan | string };

export type TestsWhyOptions = SavedPlanInput & {
  /** Live Cargo planning requires changed and excludes plan, planJson and tsconfig. */
  framework?: "cargo";
  /** Project root. Defaults to the current working directory. */
  root?: string;
  /** Path to the no-mistakes config file (e.g. .no-mistakes.yml). Auto-discovered in root if omitted. */
  config?: string;
  /** Path to tsconfig.json for alias resolution. Searched upward if omitted. */
  tsconfig?: string;
  test: string;
  changed?: string;
};

export interface WhyStep {
  fallbackReason?: string;
  node: string;
  via?: string | null;
  detail?: ImpactEdgeDetail | null;
}

/** A compact saved plan; older or hand-written input may predate its changed-file inventory. */
export type SavedCompactTestPlan = Omit<CompactTestPlan, "changedFiles"> & {
  changedFiles?: string[];
};

/** A current or pre-`changedFiles` plan accepted by saved-plan document APIs. */
export type SavedTestPlan =
  | (Omit<TestPlan, "changedFiles"> & { changedFiles?: string[] })
  | SavedCompactTestPlan;

/** CLI-written snake_case form of a current, legacy, or compact saved plan. The CLI compact wire form keeps `compactVersion` camelCase beside snake_case plan fields. */
export type SnakeCaseSavedTestPlan =
  | SerdeSnakeCase<Omit<TestPlan, "changedFiles"> & { changedFiles?: string[] }>
  | (Omit<SerdeSnakeCase<SavedCompactTestPlan>, "compact_version"> &
      ({ compactVersion: CompactJsonVersion } | { compact_version: CompactJsonVersion }));

export type TestsPlanDocumentOptions = SavedPlanInput;

export interface TestGraph {
  nodes: Array<{ name: string; type: "changed" | "test" | "intermediate" }>;
  edges: Array<{ from: string; to: string; via: string; detail?: ImpactEdgeDetail }>;
}
