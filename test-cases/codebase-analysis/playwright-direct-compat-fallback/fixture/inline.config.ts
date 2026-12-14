declare function makeBaseUrl(): string;
declare function getTestId(): string;

export default {
  use: { baseURL: "https://root.invalid", testIdAttribute: "data-root" },
  projects: [
    {
      name: "non-string-number",
      testDir: "e2e/non-string-number",
      baseURL: 123,
      testIdAttribute: false,
    },
    {
      name: "non-string-null-unary",
      testDir: "e2e/non-string-null-unary",
      baseURL: null,
      testIdAttribute: -1,
    },
    {
      name: "opaque-runtime-expr",
      testDir: "e2e/opaque-runtime-expr",
      baseURL: makeBaseUrl(),
      testIdAttribute: getTestId(),
    },
    {
      name: "non-string-with-use-override",
      testDir: "e2e/non-string-with-use-override",
      baseURL: 123,
      testIdAttribute: false,
      use: {
        baseURL: "https://nested.invalid",
        testIdAttribute: "data-nested",
      },
    },
    {
      name: "string-with-opaque-use",
      testDir: "e2e/string-with-opaque-use",
      baseURL: "https://direct.invalid",
      testIdAttribute: "data-direct",
      use: {
        baseURL: makeBaseUrl(),
        testIdAttribute: getTestId(),
      },
    },
    {
      name: "nested-non-string-use",
      testDir: "e2e/nested-non-string-use",
      use: {
        baseURL: 123,
        testIdAttribute: false,
      },
    },
  ],
};
