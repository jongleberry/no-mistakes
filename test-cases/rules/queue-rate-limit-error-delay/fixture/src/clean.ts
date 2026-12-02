import { BroadcastWorker, GroupRateLimitError, Worker } from "glide-mq";
import { ProviderRateLimitError } from "./custom-error";

class LocalRateLimitError extends Error {
  constructor() {
    super("local");
  }
}

export function cleanWorkerRateLimitCases(retryAfterMs: number): never {
  if (Math.random() > 0.85) {
    throw Object.assign(new Worker.RateLimitError(), { delayMs: retryAfterMs });
  }
  if (Math.random() > 0.7) {
    throw Object.assign(new Worker.RateLimitError(), { delayMs: 5000 });
  }
  if (Math.random() > 0.55) {
    const err = new Worker.RateLimitError();
    (err as { delayMs?: number }).delayMs = retryAfterMs;
    throw err;
  }
  if (Math.random() > 0.4) {
    const err = new Worker.RateLimitError();
    (err as { delayMs?: number })["delayMs"] = 2500;
    void err.message;
    throw err;
  }
  if (Math.random() > 0.25) {
    const err = new Worker.RateLimitError();
    Object.assign(err, { delayMs: retryAfterMs });
    throw err;
  }
  const broadcastErr = Object.assign(new BroadcastWorker.RateLimitError(), {
    delayMs: retryAfterMs,
  });
  throw broadcastErr;
}

export function cleanGroupAndCustomCases(retryAfterMs: number): never {
  if (Math.random() > 0.75) {
    throw new GroupRateLimitError(5000);
  }
  if (Math.random() > 0.5) {
    throw new GroupRateLimitError(retryAfterMs);
  }
  if (Math.random() > 0.25) {
    throw new ProviderRateLimitError("429", { retryAfterMs });
  }
  throw new LocalRateLimitError();
}


export function reassignedFactoryAlias(): never {
  const Root = makeRateLimitConstructor();
  let Alias: ErrorConstructor = Root;
  Alias = TypeError;
  throw new Alias();
}

function makeRateLimitConstructor(): ErrorConstructor {
  return Error;
}


declare const UninitializedConstructor: ErrorConstructor;

export function throwFromExternalConstructor(): never {
  throw new UninitializedConstructor();
}

export function throwWithStableObjectAlias(): never {
  const error = new Worker.RateLimitError();
  const alias = Object.assign(error, { delayMs: 1000 });
  alias.delayMs = 2000;
  throw error;
}

export function throwAfterDestructuringDelayRead(): never {
  const error = Object.assign(new Worker.RateLimitError(), { delayMs: 1000 });
  let delay: number;
  [delay = error.delayMs] = [];
  void delay;
  throw error;
}

export function throwFreshDelayInForOf(jobs: string[]): void {
  for (const job of jobs) {
    const error = new Worker.RateLimitError();
    error.delayMs = 1000;
    if (job) throw error;
  }
}

export function throwFreshDelayInForIn(jobs: Record<string, unknown>): void {
  for (const job in jobs) {
    let error = new Worker.RateLimitError();
    error.delayMs = 1000;
    if (job) throw error;
  }
}

export function throwFreshDelayInFor(count: number): void {
  for (let index = 0; index < count; index++) {
    const error = new Worker.RateLimitError();
    error.delayMs = 1000;
    if (index > 0) throw error;
  }
}

export function throwFreshDelayInWhile(next: () => boolean): void {
  while (next()) {
    const error = new Worker.RateLimitError();
    error.delayMs = 1000;
    if (next()) throw error;
  }
}

export function throwFreshDelayInDoWhile(next: () => boolean): void {
  do {
    const error = new Worker.RateLimitError();
    error.delayMs = 1000;
    if (next()) throw error;
  } while (next());
}

export function discardAssignedError(): void {
  Object.assign(new Worker.RateLimitError(), { delayMs: 1000 });
}
