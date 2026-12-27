import { Queue, Worker } from "bullmq";

export const mail = new Queue("mail");

export function createWorker(name, processor) {
  return new Worker(name, processor);
}
