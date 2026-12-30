import type { ESLint, Linter } from "eslint";

export type NoMistakesPlugin = ESLint.Plugin & {
  rules: NonNullable<ESLint.Plugin["rules"]>;
  configs: {
    recommended: Linter.Config;
    strict: Linter.Config;
  };
};
