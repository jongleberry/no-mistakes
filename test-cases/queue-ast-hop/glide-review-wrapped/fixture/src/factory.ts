import { BroadcastWorker } from "glide-mq";

export function createWorker(name, processor) {
  return new BroadcastWorker(name, job => processor(job), { subjects: ["orders.*"] });
}
