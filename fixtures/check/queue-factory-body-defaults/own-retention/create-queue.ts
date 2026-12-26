import { Queue, type QueueOptions } from "bullmq";

const connection = { host: "localhost" };

export function createKeepingQueue(name: string, options?: Partial<QueueOptions>) {
  return new Queue(name, {
    connection,
    defaultJobOptions: {
      ...options?.defaultJobOptions,
      removeOnFail: false,
    },
  });
}

export function createOpenQueue(name: string, options?: Partial<QueueOptions>) {
  return new Queue(name, {
    connection,
    defaultJobOptions: {
      removeOnComplete: true,
      removeOnFail: false,
      ...options?.defaultJobOptions,
    },
  });
}

export function createOrderedQueue(name: string, options?: Partial<QueueOptions>) {
  return new Queue(name, {
    connection,
    defaultJobOptions: {
      ...options?.defaultJobOptions,
      removeOnComplete: true,
      removeOnFail: true,
    },
    ...options,
  });
}
