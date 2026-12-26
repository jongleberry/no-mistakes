import { Queue, type QueueOptions } from "bullmq";

type Input = Partial<QueueOptions> & { name: string };

const connection = { host: "localhost" };

export function createQueue({ name, ...options }: Input) {
  return new Queue(name, { connection, ...options });
}

export function createPlainQueue(input: Input) {
  return new Queue(input.name, { connection, defaultJobOptions: input.defaultJobOptions });
}

export function createFilledQueue(input: Input) {
  const queueOptions: QueueOptions = { connection };
  Object.assign(queueOptions, input);
  return new Queue(input.name, queueOptions);
}
