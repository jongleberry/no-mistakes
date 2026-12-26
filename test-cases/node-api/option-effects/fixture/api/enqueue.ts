import type { Queue } from "bullmq";

export const enqueueJob = (queue: Queue, name: string, data: object) =>
  queue.add(name, data, { attempts: 3 });
