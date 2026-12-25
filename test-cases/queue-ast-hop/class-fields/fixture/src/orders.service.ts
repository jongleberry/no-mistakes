import { Queue } from "bullmq";

export class OrdersService {
  private readonly queue = new Queue("orders");

  async create(id: string) {
    await this.queue.add("create", { id });
  }

  async retry(id: string) {
    const job = await this.queue.getJob(id);
    if (await job?.isFailed()) await job.retry();
  }
}
