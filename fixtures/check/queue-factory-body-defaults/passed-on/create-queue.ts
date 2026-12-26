import { Queue, type QueueOptions } from "bullmq";

export function createMemberQueue(name: string, options: Partial<QueueOptions> = {}) {
  return new Queue(name, { connection: {}, defaultJobOptions: options.defaultJobOptions });
}

export function createOptionalQueue(name: string, options?: Partial<QueueOptions>) {
  return new Queue(name, { connection: {}, defaultJobOptions: options?.defaultJobOptions });
}

export const createDestructuredQueue = (
  name: string,
  { defaultJobOptions, ...rest }: Partial<QueueOptions> = {},
) => new Queue(name, { connection: {}, defaultJobOptions, ...rest });

export function createFallbackQueue(name: string, options?: Partial<QueueOptions>) {
  return new Queue(name, {
    connection: {},
    defaultJobOptions: options?.defaultJobOptions ?? { attempts: 5 },
  });
}
