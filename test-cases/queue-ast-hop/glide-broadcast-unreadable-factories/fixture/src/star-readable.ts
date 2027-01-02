import { BroadcastWorker } from "glide-mq";

type Processor = (job: { data: unknown }) => unknown;

export function mixedFactory(name: string, processor: Processor) {
  return new BroadcastWorker(name, processor, { subscription: "star" });
}
