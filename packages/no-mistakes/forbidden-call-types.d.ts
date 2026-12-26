import type { Unanalyzable } from "./traversal-types";

/** Bounded source literals; no source code is evaluated. */
export type ForbiddenCallArgumentLiteral = string | number | boolean | null;
export type ForbiddenCallUnknownArguments = "finding" | "ignore";
export type ForbiddenCallArgumentPredicate = {
  /** Zero-based argument index, from 0 through 31. */
  position: number;
  /** Optional single literal options-property name. */
  property?: string;
} & (
  | { equals: ForbiddenCallArgumentLiteral; arrayIncludes?: never; arrayExcludes?: never }
  | { arrayIncludes: ForbiddenCallArgumentLiteral; equals?: never; arrayExcludes?: never }
  | { arrayExcludes: ForbiddenCallArgumentLiteral; equals?: never; arrayIncludes?: never }
);
export interface ForbiddenCallArgumentConditions {
  /** Between one and sixteen conjunctive predicates. */
  all: ForbiddenCallArgumentPredicate[];
}

/** Zero-based argument of an unshadowed global call. */
export interface ForbiddenCallCallbackSelector {
  global: string;
  argument: number;
}
export interface ForbiddenCallCallbackRoot {
  callbackOf: ForbiddenCallCallbackSelector;
  files: string | string[];
}

/** A Swift declaration named by its repository-relative file and symbol, e.g. Mailer.send(to:). */
export interface ForbiddenCallSwiftFunction {
  function: { file: string; symbol: string };
}

export type ForbiddenCallSwiftRoot =
  | ForbiddenCallSwiftFunction
  | { file: string }
  | { module: string }
  | { glob: string | string[] };

/** Options for a forbidden-calls application over packages in tests.swift.packages. */
export interface ForbiddenCallSwiftOptions {
  swift: true;
  roots: ForbiddenCallSwiftRoot[];
  excludeRoots?: string | string[];
  traversal?: "direct" | "file" | "transitive";
  maxDepth?: number;
  /** Omit only when reporting unknown calls. */
  targets?: ForbiddenCallSwiftFunction[];
  /** Defaults to calls. Use "construct" for initializers. */
  invocations?: ("call" | "construct")[];
  unknownCalls?: "finding" | "ignore";
  unanalyzable?: Unanalyzable;
}
