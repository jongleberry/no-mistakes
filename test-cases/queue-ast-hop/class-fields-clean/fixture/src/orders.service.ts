import { Queue } from "bullmq";

export class OrdersService {
  private readonly queue = new Queue("orders", {
    defaultJobOptions: { removeOnComplete: true, removeOnFail: { count: 100 } },
  });

  async create(id: string) {
    await this.queue.add("create", { id });
  }

  async retry(id: string) {
    const order = await this.pending(id);
    if (order) await this.queue.add("create", { id });
  }

  private async pending(id: string) {
    return id;
  }
}

export default new Queue("exported", {
  defaultJobOptions: { removeOnComplete: true, removeOnFail: true },
});
