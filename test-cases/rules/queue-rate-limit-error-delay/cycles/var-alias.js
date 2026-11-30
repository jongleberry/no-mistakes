import { Worker } from "glide-mq";

export function throwWithRedeclaredObjectAlias() {
  const error = new Worker.RateLimitError();
  var alias = Object.assign(error, { delayMs: 1000 });
  var alias = Object.assign(alias, { delayMs: 0 });
  throw error;
}
