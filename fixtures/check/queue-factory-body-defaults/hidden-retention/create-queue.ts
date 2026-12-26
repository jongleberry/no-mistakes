import { Queue, type QueueOptions } from "bullmq";

const connection = { host: "localhost" };
const isTest = process.env.NODE_ENV === "test";

export function createConditionalQueue(name: string) {
  return new Queue(name, {
    connection,
    defaultJobOptions: { removeOnComplete: true, removeOnFail: false },
    ...(isTest && { prefix: "test" }),
  });
}

export function createTernaryQueue(name: string) {
  return new Queue(name, {
    connection,
    defaultJobOptions: { removeOnComplete: true, removeOnFail: false },
    ...(isTest ? { prefix: "test" } : {}),
  });
}

export function createRestQueue(
  name: string,
  { defaultJobOptions: _ignored, ...rest }: Partial<QueueOptions> = {},
) {
  return new Queue(name, {
    connection,
    defaultJobOptions: { removeOnComplete: true, removeOnFail: false },
    ...rest,
  });
}

export function createMergedQueue(name: string, options?: Partial<QueueOptions>) {
  return new Queue(name, {
    connection,
    defaultJobOptions: {
      ...options?.defaultJobOptions,
      removeOnComplete: true,
      removeOnFail: false,
    },
    ...(isTest && { prefix: "test" }),
  });
}

export function createForwardingQueue(name: string, options?: Partial<QueueOptions>) {
  return new Queue(name, {
    connection,
    defaultJobOptions: { removeOnComplete: true, removeOnFail: false },
    ...options,
  });
}

export function createBoundedQueue(name: string) {
  return new Queue(name, {
    connection,
    defaultJobOptions: { removeOnComplete: true, removeOnFail: 100 },
    ...(isTest && { prefix: "test" }),
  });
}
