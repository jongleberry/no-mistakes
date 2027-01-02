import { BroadcastWorker } from "glide-mq";

export function createWorker(name, processor, { trace }, options) {
  return new BroadcastWorker(name, processor, options);
}
