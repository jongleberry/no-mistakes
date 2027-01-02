import { BroadcastWorker } from "glide-mq";

export function delegate(name, processor) {
  return new BroadcastWorker(name, processor, { subjects: ["orders.*"] });
}
