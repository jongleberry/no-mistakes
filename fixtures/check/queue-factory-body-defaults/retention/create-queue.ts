import { Queue, type ConnectionOptions, type QueueOptions } from "bullmq";

export function createBoundedQueue(name: string, connection: ConnectionOptions) {
  return new Queue(name, {
    connection,
    defaultJobOptions: { attempts: 3, removeOnComplete: true, removeOnFail: 100 },
  });
}

export function createMergedQueue(name: string, options?: Partial<QueueOptions>) {
  return new Queue(name, {
    connection: {},
    defaultJobOptions: {
      removeOnComplete: true,
      removeOnFail: 100,
      ...options?.defaultJobOptions,
    },
  });
}

export function createFixedQueue(name: string, options?: Partial<QueueOptions>) {
  return new Queue(name, {
    connection: {},
    defaultJobOptions: {
      ...options?.defaultJobOptions,
      removeOnComplete: true,
      removeOnFail: 100,
    },
  });
}

export function createPartialQueue(name: string, connection: ConnectionOptions) {
  return new Queue(name, { connection, defaultJobOptions: { removeOnComplete: true } });
}

export function createKeepingQueue(name: string, connection: ConnectionOptions) {
  return new Queue(name, {
    connection,
    defaultJobOptions: { removeOnComplete: true, removeOnFail: false },
  });
}
