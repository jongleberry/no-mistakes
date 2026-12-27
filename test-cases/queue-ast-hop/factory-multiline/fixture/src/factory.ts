import { Worker } from "bullmq";

export function createWorker(name, processor) {
  return new Worker(
    name,
    processor,
  );
}
