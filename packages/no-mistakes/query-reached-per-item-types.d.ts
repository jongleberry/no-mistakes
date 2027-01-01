import type { Unanalyzable } from "./traversal-types";

/** A reviewed allowance in repository-relative source coordinates. */
export interface QueryReachedPerItemAllowEntry {
  file: string;
  /** Exact enclosing caller name; combines with callee and line when supplied. */
  function?: string;
  callee?: string;
  line?: number;
}

/**
 * Options in a `query-reached-per-item` rule application selected by `config`.
 * Inherited loops follow a proven local override and its explicit super calls.
 * A subclass replacing the loop contributes its override only if it delegates to the loop.
 * A replaced loop is skipped even if its base method queries. Constructors still chain through super().
 * Type annotations alone do not widen the possible receiver set.
 * Exporting a local class alias keeps the hierarchy open.
 * Open hierarchies retain both base and possible override paths inside callbacks.
 * Findings include proven effect paths from inline and const-bound conditional callbacks.
 * A reachable factory arm without a proven sink produces an unresolved-dispatch advisory.
 * Proven whole-chunk reads are exempt. Inline maps may return element- or index-derived
 * values, or select distinct scalar literals with an element-dependent ternary
 * or an if/else whose arms each directly return a literal. Identical labels,
 * indexed fallbacks into the source and missing returns do not prove a batch.
 * Chunk exemptions require a stable slice source and a proven result for each
 * reachable branch of a short-circuit mapper return. Unshadowed undefined is a scalar fallback.
 * Storing a source alias in a container loses the proof. A comparison result keeps it.
 * Mapping a fresh slice inline is supported. Dynamic keys and shallow copies can expose nested limits.
 * Receiver dispatch accounts for namespace exports, super delegation and explicit array callback receivers.
 * Reading a scalar through a dynamic key preserves the proof. Dots inside a literal key stay part of that key.
 */
export interface QueryReachedPerItemOptions {
  unanalyzable?: Unanalyzable;
  /** Effect sinks to check. */
  effects: string[];
  allow?: QueryReachedPerItemAllowEntry[];
  /** Exempt proven sequential page reads in counted cursor loops and, with checkRecursion, recursion. Defaults to false. */
  exemptCappedCursorPageReads?: boolean;
  /** Report recursion that repeats a configured effect sink. Once-only retries stay quiet. Uncertain paths follow unanalyzable. Defaults to false. */
  checkRecursion?: boolean;
  /**
   * Shipped language frontends that also project per-item call-policy facts.
   * TypeScript stays on when this is omitted. Each name needs its configured
   * `tests` root.
   */
  languages?: string[];
}
