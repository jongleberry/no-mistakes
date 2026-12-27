import type { Unanalyzable } from "./traversal-types";

/** AST-backed TypeScript declarations selected by finite-set-consistency. */
export type TypeScriptLiteralSetKind = "ts-literal-union" | "ts-const-object-values";

export interface TypeScriptLiteralSet {
  name: string;
  kind: TypeScriptLiteralSetKind;
  file: string;
  target: string;
  /** Select one required field of a ts-literal-union object type or interface. */
  property?: string;
  excludeValues?: string[];
  stripPrefix?: string;
  excludePrefix?: string;
  minSize?: number;
}

export interface FiniteSetComparison {
  left: string;
  right: string;
  mode?: "equal-set" | "glob-coverage" | "mention";
  message?: string;
}

/** Options for comparing named TypeScript declarations across files. */
export interface TypeScriptLiteralSetOptions {
  unanalyzable?: Unanalyzable;
  sets: TypeScriptLiteralSet[];
  comparisons: FiniteSetComparison[];
}
