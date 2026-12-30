import type {
  SnakeCaseSavedTestPlan,
  SnakeCaseTestAuditObservationsArtifact,
  SnakeCaseTestAuditPlanArtifact,
  TestsAuditOptions,
  TestsPlanDocumentOptions,
  TestsWhyOptions,
} from "../../../packages/no-mistakes/index.js";

const savedPlan = {
  changed_files: ["src/ledger.ts"],
  unaccounted_changed_files: ["runner.config.mjs"],
  selected_tests: [
    {
      test_file: "tests/ledger.test.mts",
      confidence: "high",
      reasons: [
        {
          changed_file: "src/ledger.ts",
          path: ["src/ledger.ts", "tests/ledger.test.mts"],
          via: ["import"],
          via_details: [
            {
              type: "resource",
              consumer_file: "tests/ledger.test.mts",
              call_sites: [{ call_kind: "read-file", line: 4 }],
            },
          ],
        },
      ],
      targets: [
        {
          runner: "vitest",
          base_command: ["vitest", "run"],
          runner_args: ["--pool=forks"],
        },
      ],
    },
  ],
  warnings: [
    {
      type: "unknown-changed-file",
      message: "The changed file is unknown.",
      file: "runner.config.mjs",
      line: 1,
    },
  ],
  fallback_triggered: false,
  fallback_reason: null,
  execution_targets: [
    {
      runner: "vitest",
      base_command: ["vitest", "run"],
      runner_args: ["--pool=forks"],
      test_files: ["tests/ledger.test.mts"],
    },
  ],
  inventory: {
    scope: "repository",
    total_files: 2,
    skipped_files: 0,
    sources: {
      repository: 2,
      projects: 0,
      runner_tests: 1,
      runner_setups: 0,
      framework_scope: 1,
      imports: 1,
      explicit_inputs: 1,
    },
  },
} satisfies SnakeCaseSavedTestPlan;

const compactPlan = {
  compact_version: 1,
  selected_tests: [],
  warnings: [{ type: "unknown-changed-file", file: "runner.config.mjs" }],
  fallback_triggered: true,
  messages: { "unknown-changed-file": "Unknown changed file {file}" },
} satisfies SnakeCaseSavedTestPlan;

const provenance = {
  checkout_revision: "0123456789abcdef0123456789abcdef01234567",
  source_digest: "a".repeat(64),
  scope_digest: "b".repeat(64),
};

const auditPlan = {
  schema_version: 1,
  provenance,
  plan: {
    selected_tests: [],
    warnings: [],
    fallback_triggered: false,
  },
  changed_files: ["src/ledger.ts"],
  changed_symbols: [{ file: "src/ledger.ts", symbol: "writeLedger" }],
} satisfies SnakeCaseTestAuditPlanArtifact;

const observations = {
  schema_version: 1,
  provenance,
  granularity: "per-test-file",
  suite: "full",
  complete: true,
  tests: [
    {
      test_file: "tests/ledger.test.mts",
      executed_files: ["tests/ledger.test.mts", "src/ledger.ts"],
      executed_symbols: [{ file: "src/ledger.ts", symbol: "writeLedger" }],
      trace_complete: true,
    },
  ],
} satisfies SnakeCaseTestAuditObservationsArtifact;

export const whyOptions = {
  planJson: savedPlan,
  test: "tests/ledger.test.mts",
} satisfies TestsWhyOptions;

export const compactDocument = { planJson: compactPlan } satisfies TestsPlanDocumentOptions;

export const auditOptions = {
  planJson: auditPlan,
  observationsJson: observations,
} satisfies TestsAuditOptions;
