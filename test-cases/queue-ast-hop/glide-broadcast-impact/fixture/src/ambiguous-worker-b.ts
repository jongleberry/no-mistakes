import { BroadcastWorker } from "glide-mq";

type Processor = (job: { data: unknown }) => unknown;

export function createWorker(name: string, processor: Processor, options: object) {
  return new BroadcastWorker(name, processor, options);
}
