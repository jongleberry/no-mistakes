import { Worker } from "glide-mq";

class Reset {
  constructor(error: Error & { delayMs?: number }) {
    error.delayMs = 0;
    throw error;
  }
}

export function passAssignedErrorToConstructor(): void {
  new Reset(Object.assign(new Worker.RateLimitError(), { delayMs: 1000 }));
}

export function throwAssignedErrorFromArray(): never {
  const errs = [Object.assign(new Worker.RateLimitError(), { delayMs: 1000 })];
  errs[0].delayMs = 0;
  throw errs[0];
}

export function throwAssignedErrorFromObject(): never {
  const box = { error: Object.assign(new Worker.RateLimitError(), { delayMs: 1000 }) };
  box.error.delayMs = 0;
  throw box.error;
}

export function returnAssignedError(): Error {
  return Object.assign(new Worker.RateLimitError(), { delayMs: 1000 });
}

export const returnAssignedErrorArrow = (): Error =>
  Object.assign(new Worker.RateLimitError(), { delayMs: 1000 });

export function directThrowControl(): never {
  throw Object.assign(new Worker.RateLimitError(), { delayMs: 1000 });
}

export function discardedExpressionControl(): void {
  Object.assign(new Worker.RateLimitError(), { delayMs: 1000 });
}

export function stableLocalAliasControl(): never {
  const error = Object.assign(new Worker.RateLimitError(), { delayMs: 1000 });
  throw error;
}
