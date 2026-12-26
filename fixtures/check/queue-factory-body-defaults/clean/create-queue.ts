import { Queue, type QueueOptions } from "bullmq";

export function createQueue(name: string) {
  return new Queue(name, { defaultJobOptions: { attempts: 3 } });
}

export function createMergedQueue(name: string, options?: Partial<QueueOptions>) {
  return new Queue(name, {
    ...options,
    defaultJobOptions: { attempts: 3, ...options?.defaultJobOptions },
  });
}
