import { Queue, Worker } from "bullmq";

export function createQueue(name: string) {
  return new Queue(name);
}

export function createWorker(name: string, processor: (job: any) => Promise<void>) {
  return new Worker(name, processor);
}

export function enqueueMail(queue: any, job: string, payload: unknown) {
  return queue.add(job, payload);
}
