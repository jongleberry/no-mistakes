import type { Unanalyzable } from "./traversal-types";

export interface RetryIdempotencyHelperTarget {
  /** Import specifier or repository module exporting the retry helper. */
  module: string;
  /** Exported symbol or dotted static member path (for example `retry` or `client.retry`). */
  export: string;
  /** Zero-based argument index receiving the retried callback or options object (default `0`). */
  callbackArgument?: number;
  /** Optional property name on the `callbackArgument` options object that holds the callback. */
  callbackProperty?: string;
}

export interface RetryIdempotencyModuleProducer {
  /** Import specifier or repository module exporting the fresh-value producer. */
  module: string;
  /** Exported symbol or dotted static member path (for example `randomUUID` or `v4`). */
  export: string;
  global?: never;
}

export interface RetryIdempotencyGlobalProducer {
  /** Unshadowed global dotted call path (for example `crypto.randomUUID`). */
  global: string;
  module?: never;
  export?: never;
}

export type RetryIdempotencyProducerTarget =
  | RetryIdempotencyModuleProducer
  | RetryIdempotencyGlobalProducer;

export interface NoFreshIdempotencyKeyInRetryOptions {
  /** Configured retry helpers whose callbacks must not generate fresh idempotency keys. */
  retries: RetryIdempotencyHelperTarget[];
  /** Configured fresh-value producers (globals or module exports). */
  producers: RetryIdempotencyProducerTarget[];
  /** Case-sensitive object property names that carry an idempotency key. */
  keyFields?: string[];
  /** Case-insensitive HTTP header names that carry an idempotency key. */
  keyHeaders?: string[];
  /** Policy for ambiguous or untraceable wiring (default `"advise"`). */
  unanalyzable?: Unanalyzable;
}
