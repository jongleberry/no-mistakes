import { Worker } from "glide-mq";

export function updatedDelay() {
  const error = new Worker.RateLimitError("update");
  error.delayMs--;
  throw error;
}

export function deletedDelay() {
  const error = new Worker.RateLimitError("delete");
  delete error.delayMs;
  throw error;
}

export function compoundDelay() {
  const error = new Worker.RateLimitError("compound");
  error.delayMs -= 1000;
  throw error;
}

export function conditionalDelay(flag) {
  const error = new Worker.RateLimitError("conditional");
  if (flag) error.delayMs = 1000;
  throw error;
}

export function computedCleanup(key) {
  const error = Object.assign(new Worker.RateLimitError("computed"), { delayMs: 1000 });
  try {
    throw error;
  } finally {
    delete error[key];
  }
}

export function knownCleanup() {
  const error = Object.assign(new Worker.RateLimitError("known"), { delayMs: 1000 });
  try {
    throw error;
  } finally {
    delete error.delayMs;
  }
}

export function factoryWithMultipleWrites(make) {
  let Constructor = make();
  Constructor = TypeError;
  Constructor = RangeError;
  throw new Constructor("multi");
}

export function factoryWithDestructuringWrite(make) {
  let Constructor = make();
  [Constructor] = [TypeError];
  throw new Constructor("destructuring");
}

export function factoryWithCallWrite(make) {
  let Constructor = make();
  Constructor = make();
  throw new Constructor("call");
}

export function factoryOverwrittenWithBuiltin(make) {
  let Constructor = make();
  Constructor = TypeError;
  throw new Constructor("builtin");
}

export function destructuredAssignResult() {
  const { delayMs } = Object.assign(new Worker.RateLimitError("destructured"), { delayMs: 1000 });
  return delayMs;
}
