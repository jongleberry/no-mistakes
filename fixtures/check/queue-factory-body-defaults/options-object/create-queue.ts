import { Queue, type QueueOptions } from "bullmq";

const connection = { host: "localhost" };
const defaultsKey: string = process.env.DEFAULTS_KEY ?? "defaultJobOptions";
const shared = { defaultJobOptions: { removeOnComplete: true } };

export function createComputedQueue(name: string, options?: Partial<QueueOptions>) {
  return new Queue(name, { connection, [defaultsKey]: options?.defaultJobOptions });
}

export function createGetterQueue(name: string, options?: Partial<QueueOptions>) {
  return new Queue(name, {
    connection,
    get defaultJobOptions() {
      return options?.defaultJobOptions;
    },
  });
}

export function createMethodQueue(name: string, options?: Partial<QueueOptions>) {
  return new Queue(name, {
    connection,
    ...options,
    toString() {
      return name;
    },
  } as QueueOptions);
}

export function createSharedQueue(name: string, options?: Partial<QueueOptions>) {
  return new Queue(name, { connection, ...shared, ...options });
}

export function createTwiceQueue(
  name: string,
  options?: Partial<QueueOptions>,
  overrides?: Partial<QueueOptions>,
) {
  return new Queue(name, { connection, ...options, ...overrides });
}
