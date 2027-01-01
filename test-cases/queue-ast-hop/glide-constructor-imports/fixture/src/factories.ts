import { BroadcastWorker } from "glide-mq";
export function createWorker(name, processor, options = { subjects: ["first"] }) {
  if (choose()) return new BroadcastWorker(name, processor, options);
  return new BroadcastWorker(name, processor, { subjects: ["second"] });
}
