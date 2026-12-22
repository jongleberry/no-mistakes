import type {
  GithubActionsEnvPolicyOptions,
  GithubActionsEnvPolicyUnusedOptions,
  GithubActionsEnvPolicyValue,
} from "no-mistakes";

const shellInit: GithubActionsEnvPolicyValue = "/dev/null";
const options: GithubActionsEnvPolicyOptions = {
  required: { BASH_ENV: shellInit, CI_RETRIES: 3, CI_DEBUG: false },
  forbidden: ["NODE_OPTIONS"],
  unused: { allow: ["READ_BY_EXTERNAL_TOOL"] },
  include: [".github/workflows/**/*.yml"],
  unanalyzable: "advise",
};

const unused: GithubActionsEnvPolicyUnusedOptions = { allow: [] };
const disabled: GithubActionsEnvPolicyOptions = { unused: false };

export { disabled, options, unused };
