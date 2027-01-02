import { BroadcastWorker } from "glide-mq";

export function createWorker(name, processor, options) {
  const args = wrap(processor);
  return new BroadcastWorker(name, ...args, options);
}
