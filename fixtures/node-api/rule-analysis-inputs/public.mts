import type {
  CoveragePatchRuleOptions,
  DeclaredPayloadCompatibilityOptions,
  ForbiddenDependenciesOptions,
  GithubActionsDockerHostPortsOptions,
  GithubActionsNoPollWaitJobOptions,
  PlaywrightNoSerialOptions,
  PostgresMaterializedViewShapeOptions,
  PostgresRequiredPredicatesOptions,
  QueryReachedPerItemOptions,
} from "../../../packages/no-mistakes/index.js";

export const coverage = {
  base: "HEAD",
  lcovFiles: ["coverage/lcov.info"],
  lcovProviders: { "coverage/lcov.info": "bun" },
  lcovProviderMode: "executable-lines",
  min: 95,
  unanalyzable: "report",
} satisfies CoveragePatchRuleOptions;

export const payload = {
  contracts: [{ name: "job", producer: { file: "send.json" }, consumer: { file: "receive.json" } }],
  effort: "low",
  unanalyzable: "report",
} satisfies DeclaredPayloadCompatibilityOptions;

export const dependencies = {
  roots: ["app/src/lib.rs"],
  forbiddenFiles: ["db/src/lib.rs"],
  relationships: ["rust"],
  unanalyzable: "advise",
} satisfies ForbiddenDependenciesOptions;

export const ports = { unanalyzable: "ignore" } satisfies GithubActionsDockerHostPortsOptions;
export const polling = {
  pollCommands: ["gh run view"],
  unanalyzable: "advise",
} satisfies GithubActionsNoPollWaitJobOptions;
export const serial = { unanalyzable: "advise" } satisfies PlaywrightNoSerialOptions;
export const views = { unanalyzable: "report" } satisfies PostgresMaterializedViewShapeOptions;
export const predicates = {
  relations: [{ table: "items", requireColumns: ["account_id"] }],
  effort: "low",
} satisfies PostgresRequiredPredicatesOptions;
export const queries = {
  effects: ["store"],
  unanalyzable: "advise",
} satisfies QueryReachedPerItemOptions;
