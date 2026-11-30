import { Worker } from "glide-mq";

export function throwAfterRedeclaredAssignment(): never {
  var error = new Worker.RateLimitError();
  var error = Object.assign(error, { delayMs: 5000 });
  throw error;
}
