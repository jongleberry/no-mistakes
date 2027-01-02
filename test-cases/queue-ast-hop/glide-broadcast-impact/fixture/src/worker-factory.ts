import { BroadcastWorker } from "glide-mq";

type Processor = (job: { data: unknown }) => unknown;

export function createWorker(name: string, processor: Processor, options: object) {
  return new BroadcastWorker(name, processor, options);
}

export function createOrderWorker(name: string, processor: Processor) {
  return new BroadcastWorker(name, processor, {
    subscription: "factory-fixed",
    subjects: ["orders.*"],
  });
}

declare const factoryFilters: string[];

export function createDynamicOrderWorker(name: string, processor: Processor) {
  return new BroadcastWorker(name, processor, {
    subscription: "factory-dynamic",
    subjects: factoryFilters,
  });
}
