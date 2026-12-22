import type { GhApiArgumentSafetyOptions, GhApiWrapperTarget } from "no-mistakes";

const wrapper: GhApiWrapperTarget = {
  module: "./src/helpers/gh-exec.ts",
  export: "runGhApi",
  argumentPosition: 1,
  includesApi: false,
};

const options: GhApiArgumentSafetyOptions = {
  wrappers: [
    wrapper,
    {
      module: "@acme/cli",
      export: "execTool",
    },
  ],
  shellFiles: ["scripts/**/*.sh"],
  endpointMessage: "Use -f/-F fields instead of a query string.",
  methodMessage: "Pass -X GET explicitly with field flags.",
  shellQuotingMessage: "Quote the gh api endpoint path.",
  unanalyzable: "report",
};

export { options };
