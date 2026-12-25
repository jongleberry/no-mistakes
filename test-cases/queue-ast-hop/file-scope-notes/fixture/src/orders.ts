import { Queue, type JobsOptions } from "bullmq";
import { enqueueConfigured } from "./enqueue";

const orders = new Queue("orders");

export async function importOrder(id: string, options: JobsOptions) {
  await orders.add("import", { id }, options);
}

export class Retries {
  constructor(private readonly queue: Queue) {}

  async retry(id: string) {
    const job = await this.queue.getJob(id);
    if (await job?.isFailed()) await job.retry();
  }
}

export function send(queues: Record<string, Queue>) {
  return enqueueConfigured(queues.orders, "send");
}

export class Held {
  private held = new Queue("held");
}

export const reports = new Queue("reports");
