/** Comment and attribute directives selectable by the forbidden-lint-suppressions check. */
export type ForbiddenLintSuppressionDirective =
  | "eslint-disable"
  | "eslint-disable-line"
  | "eslint-disable-next-line"
  | "oxlint-disable"
  | "oxlint-disable-line"
  | "oxlint-disable-next-line"
  | "@ts-ignore"
  | "@ts-expect-error"
  | "@ts-nocheck"
  | "biome-ignore"
  | "#pragma warning disable"
  | "SuppressMessage"
  | "swiftlint:disable"
  | "swiftlint:disable:this"
  | "swiftlint:disable:next"
  | "swiftlint:disable:previous"
  | "noqa"
  | "ruff: noqa"
  | "type: ignore"
  | "nolint"
  | "lint:ignore";

/** Options for the opt-in forbidden-lint-suppressions repository check. */
export interface ForbiddenLintSuppressionsOptions {
  /** Required, nonempty repository-relative file globs; intersect the application scope. */
  files: string[];
  /** Exact forbidden lint rule identifiers. Default: []. */
  ruleIds?: string[];
  /** Literal forbidden lint rule identifier prefixes. Default: []. */
  rulePrefixes?: string[];
  /** Defaults to ESLint, oxlint, C#, Swift, Python and Go directives. TypeScript and Biome are opt-in. */
  directives?: ForbiddenLintSuppressionDirective[];
  /** Also reject selected lint directives with no rule identifiers. Default: false. */
  banBlanketDisable?: boolean;
  /** Custom diagnostic explanation for agents. */
  message?: string;
}

/** Linter selected by the lint-rule-enforcement check. */
export type LintRuleEnforcementLinter = "eslint" | "oxlint" | "eslint-legacy" | "biome";

/** Options for the opt-in lint-rule-enforcement repository check. */
export interface LintRuleEnforcementOptions {
  linter: LintRuleEnforcementLinter;
  /** Repository-relative path to the exact configuration used by the lint gate. */
  configFile: string;
  /** Lint rules that must be enabled at error in the selected files. */
  requiredRules: string[];
}
