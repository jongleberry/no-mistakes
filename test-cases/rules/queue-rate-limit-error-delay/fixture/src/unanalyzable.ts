import { GroupRateLimitError, Worker } from "glide-mq";
import { Worker as BarrelWorker } from "./barrel";
import { ProviderRateLimitError as FactoryProviderRateLimitError } from "./factory-error";
import { GroupRateLimitError as StarGroupRateLimitError } from "./star-barrel";
import { ProviderRateLimitError, type ProviderLimitOptions } from "./custom-error";

declare function attachDelay(err: Error): void;
declare function getErr(): new () => Error;

export function throwFactoryAlias(): never {
  const Constructor = getErr();
  const Alias = Constructor;
  throw new Alias();
}

export function throwAfterAlias(): never {
  const error = Object.assign(new Worker.RateLimitError(), { delayMs: 1000 });
  const alias = error;
  alias.delayMs = 0;
  throw error;
}

export function throwAfterReplacement(): never {
  let error = Object.assign(new Worker.RateLimitError(), { delayMs: 1000 });
  error = new Error('replacement');
  throw error;
}

export function throwWithCleanup(): never {
  const error = Object.assign(new Worker.RateLimitError(), { delayMs: 1000 });
  try {
    throw error;
  } finally {
    error.delayMs = 0;
  }
}

export function passAssignedError() {
  attachDelay(Object.assign(new Worker.RateLimitError(), { delayMs: 1000 }));
}

export function triggerWorkerUnanalyzable(
  flag: boolean,
  extra: Record<string, unknown>,
  key: string,
): Error {
  if (flag && Math.random() > 0.8) {
    throw Object.assign(new Worker.RateLimitError(), extra);
  }
  if (flag && Math.random() > 0.6) {
    throw Object.assign(new Worker.RateLimitError(), { ...extra });
  }
  if (flag && Math.random() > 0.4) {
    const conditional = new Worker.RateLimitError();
    if (flag) {
      (conditional as { delayMs?: number }).delayMs = 5000;
    }
    throw conditional;
  }
  if (flag && Math.random() > 0.2) {
    const escaped = new Worker.RateLimitError();
    attachDelay(escaped);
    throw escaped;
  }
  if (flag) {
    const computed = new Worker.RateLimitError();
    (computed as unknown as Record<string, unknown>)[key] = 5000;
    throw computed;
  }
  return new Worker.RateLimitError();
}

export function triggerSpread(args: [number?]): never {
  throw new GroupRateLimitError(...args);
}

export function triggerStarReexport(): never {
  if (Math.random() > 0.5) {
    throw new BarrelWorker.RateLimitError();
  }
  throw new StarGroupRateLimitError();
}

export function triggerOpaqueOptions(opts: ProviderLimitOptions): never {
  if (Math.random() > 0.5) {
    throw new ProviderRateLimitError("429", opts);
  }
  throw new ProviderRateLimitError("429", { ...opts });
}

export function triggerFactoryBuiltErrors(): never {
  if (Math.random() > 0.5) {
    throw new FactoryProviderRateLimitError("429");
  }
  const Err = getErr();
  throw new Err();
}

export function triggerUnresolvedCallee(dynamicPkg: {
  GroupRateLimitError: new (delayMs?: number) => Error;
}): never {
  if (Math.random() > 0.5) {
    throw new dynamicPkg.GroupRateLimitError(5000);
  }
  throw new dynamicPkg.GroupRateLimitError();
}


export function triggerDynamicFinalizerWrite(key: string): never {
  const error = Object.assign(new Worker.RateLimitError(), { delayMs: 5000 });
  try {
    throw error;
  } finally {
    delete (error as unknown as Record<string, unknown>)[key];
  }
}


export function triggerAssignedBoundEscape(): never {
  const error = new Worker.RateLimitError();
  attachDelay(Object.assign(error, { delayMs: 5000 }));
  throw error;
}

export function throwBeforeConstructorReplacement(): never {
  let Constructor = getErr();
  const error = new Constructor();
  Constructor = TypeError;
  throw error;
}

export function throwAfterConditionalConstructorReplacement(flag: boolean): never {
  let Constructor = getErr();
  if (flag) {
    Constructor = TypeError;
  }
  throw new Constructor();
}

export function throwWithUntrackedDelayAlias(): never {
  const error = new Worker.RateLimitError();
  const alias = error;
  error.delayMs = 1000;
  alias.delayMs = 0;
  throw error;
}

export function throwInLoopAfterPossibleReset(retry: () => boolean): void {
  const error = new Worker.RateLimitError();
  error.delayMs = 1000;
  while (retry()) {
    if (retry()) throw error;
    error.delayMs = 0;
  }
}

export function throwWithConditionalAssignAlias(flag: boolean): never {
  const error = new Worker.RateLimitError();
  const alias = flag ? Object.assign(error, { delayMs: 1000 }) : error;
  throw alias;
}

export function throwWithReassignedObjectAlias(): never {
  const error = new Worker.RateLimitError();
  let alias: Error & { delayMs?: number };
  alias = Object.assign(error, { delayMs: 1000 });
  alias.delayMs = 0;
  throw error;
}

export function throwWithMutableObjectAlias(): never {
  const error = new Worker.RateLimitError();
  let alias = Object.assign(error, { delayMs: 1000 });
  alias.delayMs = 0;
  alias = Object.assign(new Error(), { delayMs: 1000 });
  throw error;
}

export function rethrowAfterCatchDelayReset(): never {
  const error = Object.assign(new Worker.RateLimitError(), { delayMs: 1000 });
  try {
    throw error;
  } catch (caught) {
    error.delayMs = 0;
    throw caught;
  }
}

export function throwAfterArrayDelayWrite(): never {
  const error = Object.assign(new Worker.RateLimitError(), { delayMs: 1000 });
  [error.delayMs] = [0];
  throw error;
}

export function throwAfterDefaultedObjectDelayWrite(): never {
  const error = Object.assign(new Worker.RateLimitError(), { delayMs: 1000 });
  ({ delay: error.delayMs = 0 } = {});
  throw error;
}

export function throwAfterRestDelayWrite(): never {
  const error = Object.assign(new Worker.RateLimitError(), { delayMs: 1000 });
  [...error.delayMs] = [];
  throw error;
}

export function throwAfterHoistedConstructorInitializer(): never {
  Constructor = TypeError;
  var Constructor = getErr();
  throw new Constructor();
}

export function throwFromForHeader(next: () => boolean): void {
  for (let error = new Worker.RateLimitError(); next();) {
    error.delayMs = 1000;
    if (next()) throw error;
    error.delayMs = 0;
  }
}

export function throwFromLoopVar(next: () => boolean): void {
  while (next()) {
    var error = new Worker.RateLimitError();
    error.delayMs = 1000;
    if (next()) throw error;
  }
}

export function throwFromNestedLoop(next: () => boolean): void {
  while (next()) {
    const error = new Worker.RateLimitError();
    error.delayMs = 1000;
    while (next()) {
      if (next()) throw error;
      error.delayMs = 0;
    }
  }
}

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
