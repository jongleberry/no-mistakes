import type { Unanalyzable } from "./traversal-types";

export type TestCorrespondenceLanguage =
  | "typescript"
  | "javascript"
  | "rust"
  | "python"
  | "go"
  | "ruby"
  | "php"
  | "java"
  | "kotlin"
  | "elixir"
  | "dart"
  | "swift"
  | "csharp";
export type TestCorrespondenceDirection = "both" | "test-to-source" | "source-to-test";
export type TestCorrespondenceCheck = "location" | "subject";

export interface TestCorrespondenceOptions {
  language?: TestCorrespondenceLanguage;
  testNamePatterns?: string[];
  /** For Rust, only the implicit crate-root tests directory identifies tests by path alone. */
  testDirectories?: string[];
  sourceDirectories?: string[];
  stemSuffixesToStrip?: string[];
  integrationDirectories?: string[];
  inlineTestModules?: string[];
  direction?: TestCorrespondenceDirection;
  checks?: TestCorrespondenceCheck[];
  baselineFile?: string;
  unanalyzable?: Unanalyzable;
}
