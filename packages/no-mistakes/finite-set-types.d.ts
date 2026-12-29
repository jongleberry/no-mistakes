import type { Unanalyzable } from "./traversal-types";

/** AST-backed TypeScript declarations selected by finite-set-consistency. */
export type TypeScriptLiteralSetKind = "ts-literal-union" | "ts-const-object-values";

export interface TypeScriptLiteralVariant {
  property: string;
  value: string;
}

export interface TypeScriptLiteralSet {
  name: string;
  kind: TypeScriptLiteralSetKind;
  file: string;
  target: string;
  /** Field path for ts-literal-union, e.g. tickets.[].state. */
  property?: string;
  /** Ignore only null in the selected field's string literal union. */
  ignoreNull?: boolean;
  /** Allow optional fields and skip undefined on a ts-literal-union property path. */
  ignoreUndefined?: boolean;
  /** Select one union branch by its required string literal tag. */
  variant?: TypeScriptLiteralVariant;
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
