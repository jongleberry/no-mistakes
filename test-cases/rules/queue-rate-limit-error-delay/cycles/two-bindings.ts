import { Worker } from "glide-mq";

export function throwAfterCyclicAssignments(): never {
  let a = new Worker.RateLimitError();
  let b = Object.assign(a, { delayMs: 5000 });
  a = Object.assign(b, { delayMs: 5000 });
  b = Object.assign(a, { delayMs: 5000 });
  throw b;
}
