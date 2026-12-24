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
  ],
};
