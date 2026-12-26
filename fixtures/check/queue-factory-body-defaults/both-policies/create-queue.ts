import { Queue, type QueueOptions } from "bullmq";

export function createQueue(name: string, options?: Partial<QueueOptions>) {
  return new Queue(name, { connection: {}, ...options });
}
