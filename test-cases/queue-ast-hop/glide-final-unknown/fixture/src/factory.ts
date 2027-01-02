import { Worker } from "./missing";
import { BroadcastWorker } from "glide-mq";
export function createWorker(name, processor) {
  if (flag) return new Worker(name, processor);
  return new BroadcastWorker(name, processor);
}
