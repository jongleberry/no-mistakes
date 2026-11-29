import type { Unanalyzable } from "./traversal-types";

export type TestCorrespondenceLanguage = "typescript" | "javascript" | "rust";
export type TestCorrespondenceDirection = "both" | "test-to-source" | "source-to-test";
export type TestCorrespondenceCheck = "location" | "subject";

export interface TestCorrespondenceOptions {
  language?: TestCorrespondenceLanguage;
  testNamePatterns?: string[];
  testDirectories?: string[];
  stemSuffixesToStrip?: string[];
  integrationDirectories?: string[];
  inlineTestModules?: string[];
  direction?: TestCorrespondenceDirection;
  checks?: TestCorrespondenceCheck[];
  unanalyzable?: Unanalyzable;
}
