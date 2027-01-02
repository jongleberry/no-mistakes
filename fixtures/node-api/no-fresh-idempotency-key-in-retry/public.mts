import type {
  NoFreshIdempotencyKeyInRetryOptions,
  RetryIdempotencyGlobalProducer,
  RetryIdempotencyHelperTarget,
  RetryIdempotencyModuleProducer,
  RetryIdempotencyProducerTarget,
} from "no-mistakes";

const retryHelper: RetryIdempotencyHelperTarget = {
  module: "./src/retry",
  export: "retry",
  callbackArgument: 0,
};

const globalProducer: RetryIdempotencyGlobalProducer = {
  global: "crypto.randomUUID",
};

const moduleProducer: RetryIdempotencyModuleProducer = {
  module: "node:crypto",
  export: "randomUUID",
};

const producers: RetryIdempotencyProducerTarget[] = [globalProducer, moduleProducer];

export const options: NoFreshIdempotencyKeyInRetryOptions = {
  retries: [retryHelper],
  producers,
  keyFields: ["idempotencyKey"],
  keyHeaders: ["Idempotency-Key"],
  unanalyzable: "advise",
};
