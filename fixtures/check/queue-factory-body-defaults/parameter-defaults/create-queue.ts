import { Queue, type QueueOptions } from "bullmq";
import { SHARED_OPTIONS } from "./shared";

const DEFAULT_QUEUE_OPTIONS = { defaultJobOptions: { attempts: 3 } };

export function createInlineQueue(
  name: string,
  options: Partial<QueueOptions> = { defaultJobOptions: { attempts: 3 } },
) {
  return new Queue(name, { connection: {}, ...options });
}

export function createConstantQueue(
  name: string,
  options: Partial<QueueOptions> = DEFAULT_QUEUE_OPTIONS,
) {
  return new Queue(name, { connection: {}, ...options });
}

export function createImportedQueue(
  name: string,
  options: Partial<QueueOptions> = SHARED_OPTIONS,
) {
  return new Queue(name, { connection: {}, ...options });
}

export function createDestructuredQueue(
  name: string,
  { defaultJobOptions = { attempts: 3 } }: Partial<QueueOptions> = {},
) {
  return new Queue(name, { connection: {}, defaultJobOptions });
}

export function createReassignedQueue(name: string, options?: Partial<QueueOptions>) {
  options ??= { defaultJobOptions: { attempts: 3 } };
  return new Queue(name, { connection: {}, ...options });
}

export function createMergedQueue(name: string, options: Partial<QueueOptions> = {}) {
  Object.assign(options, SHARED_OPTIONS);
  return new Queue(name, { connection: {}, ...options });
}
