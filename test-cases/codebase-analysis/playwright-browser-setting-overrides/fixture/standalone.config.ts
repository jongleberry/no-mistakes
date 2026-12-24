declare const opaqueUse: Record<string, unknown>;
declare const opaqueProject: Record<string, unknown>;

function buildUse(options: { baseURL?: string; testIdAttribute?: string }) {
  return options;
}

const staleUse = {
  use: { baseURL: "https://stale.invalid", testIdAttribute: "data-stale" },
};

export default {
  use: { baseURL: "https://root.invalid", testIdAttribute: "data-root" },
  projects: [
    {
      name: "opaque-before",
      testDir: "e2e/opaque-before",
      use: {
        ...opaqueUse,
        baseURL: "https://restored.invalid",
        testIdAttribute: "data-restored",
      },
    },
    {
      name: "opaque-after",
      testDir: "e2e/opaque-after",
      use: {
        baseURL: "https://stale.invalid",
        testIdAttribute: "data-stale",
        ...opaqueUse,
      },
    },
    {
      baseURL: "https://stale.invalid",
      testIdAttribute: "data-stale",
      ...opaqueProject,
      name: "top-level-opaque-after",
      testDir: "e2e/top-level-opaque-after",
      testMatch: "**/*.spec.ts",
      testIgnore: [],
    },
    {
      name: "getter-after-spread",
      testDir: "e2e/getter-after-spread",
      ...staleUse,
      get use() {
        return {
          baseURL: "https://restored.invalid",
          testIdAttribute: "data-restored",
        };
      },
    },
    {
      name: "restored-later",
      testDir: "e2e/restored-later",
      ...staleUse,
      get use() {
        return {};
      },
      use: {
        ...opaqueUse,
        baseURL: "https://restored.invalid",
        testIdAttribute: "data-restored",
      },
    },
    {
      name: "helper-not-evaluated",
      testDir: "e2e/helper",
      use: buildUse({
        baseURL: "https://stale.invalid",
        testIdAttribute: "data-stale",
      }),
    },
    {
      name: "helper-spread-not-evaluated",
      testDir: "e2e/helper-spread",
      use: {
        baseURL: "https://stale.invalid",
        testIdAttribute: "data-stale",
        ...buildUse({
          baseURL: "https://stale.invalid",
          testIdAttribute: "data-stale",
        }),
      },
    },
    {
      name: "conditional-foreign-keys",
      testDir: "e2e/conditional-foreign-keys",
      use: {
        ...(process.env.CI ? { launchOptions: { slowMo: Number(process.env.SLOW_MO) } } : {}),
      },
    },
    {
      ...(process.env.CI ? { retries: Number(process.env.RETRIES) } : {}),
      name: "conditional-project-keys",
      testDir: "e2e/conditional-project-keys",
    },
    {
      name: "root-inherited",
      testDir: "e2e/root-inherited",
    },
  ],
};
