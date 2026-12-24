const sharedUse = {
  trace: "on",
  ...makeOverrides(),
};

export default {
  testDir: "e2e",
  projects: [
    {
      name: "value",
      use: {
        baseURL: process.env.BASE_URL,
        testIdAttribute: process.env.TEST_ID,
      },
    },
    {
      name: "spread",
      use: {
        baseURL: "http://localhost:3000",
        testIdAttribute: "data-qa",
        ...makeOverrides(),
      },
    },
    {
      name: "only-spread",
      use: {
        trace: "on",
        ...makeOverrides(),
      },
    },
    {
      name: "spread-in-local-object",
      use: {
        baseURL: "http://localhost:3000",
        ...sharedUse,
      },
    },
    {
      name: "method",
      use: {
        trace: "on",
        get baseURL() {
          return process.env.BASE_URL;
        },
        get testIdAttribute() {
          return process.env.TEST_ID;
        },
      },
    },
    {
      name: "computed-key",
      use: {
        baseURL: "http://localhost:3000",
        testIdAttribute: "data-qa",
        [settingName()]: "x",
      },
    },
    {
      name: "local-names",
      use: { baseURL: localUrl, testIdAttribute: localId },
    },
    {
      name: "direct-local-names",
      baseURL: localUrl,
      testIdAttribute: localId,
    },
    {
      name: "local-use",
      use: localUse,
    },
  ],
};

const localUrl = process.env.BASE_URL ?? "http://localhost:3000";
const localId = process.env.TEST_ID;
const localUse = process.env.CI ? { baseURL: localUrl, testIdAttribute: localId } : null;
