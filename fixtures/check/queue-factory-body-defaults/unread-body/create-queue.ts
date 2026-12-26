import { Queue, type QueueOptions } from "bullmq";
import { fillOptions } from "./fill-options";

const connection = { host: "localhost" };
const isTest = process.env.NODE_ENV === "test";

export function createAssignedQueue(name: string, options?: Partial<QueueOptions>) {
  const queueOptions: QueueOptions = { connection };
  Object.assign(queueOptions, options);
  return new Queue(name, queueOptions);
}

export function createWrittenQueue(name: string, options?: Partial<QueueOptions>) {
  const queueOptions: QueueOptions = { connection };
  if (options?.defaultJobOptions) queueOptions.defaultJobOptions = options.defaultJobOptions;
  return new Queue(name, queueOptions);
}

export function createHelperQueue(name: string, options?: Partial<QueueOptions>) {
  const queueOptions: QueueOptions = { connection };
  fillOptions(queueOptions, options);
  return new Queue(name, queueOptions);
}

export function createMergedQueue(name: string, options?: Partial<QueueOptions>) {
  return new Queue(name, {
    connection,
    defaultJobOptions: { removeOnComplete: true, ...(options?.defaultJobOptions ?? {}) },
  });
}

export function createSpreadQueue(name: string, options?: Partial<QueueOptions>) {
  return new Queue(name, { connection, ...(options ?? {}) });
}

export function createPrefixedQueue(name: string, options?: Partial<QueueOptions>) {
  return new Queue(name, { connection, ...options, ...(isTest && { prefix: "test" }) });
}

export function createDelayedQueue(name: string, options?: Partial<QueueOptions>) {
  return new Queue(name, {
    connection,
    defaultJobOptions: { ...options?.defaultJobOptions, ...(isTest && { delay: 1 }) },
  });
}

export function createRenamedQueue(name: string) {
  name = `mail-${name}`;
  return new Queue(name, {
    connection,
    defaultJobOptions: { attempts: 3, removeOnComplete: true, removeOnFail: 100 },
  });
}

export function createRenamedBareQueue(name: string) {
  name = `mail-${name}`;
  return new Queue(name, {
    connection,
    defaultJobOptions: { removeOnComplete: true, removeOnFail: 100 },
  });
}
