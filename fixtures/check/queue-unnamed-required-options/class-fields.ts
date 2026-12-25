import { Queue } from "bullmq";

export class UnnamedFieldService {
  private readonly queue = new Queue(process.env.QUEUE_NAME!);
  private readonly complete = new Queue(process.env.QUEUE_NAME!, {
    defaultJobOptions: { attempts: 3 },
  });

  constructor(private readonly injected: Queue) {}

  async send(id: string) {
    await this.queue.add("missing", { id });
    await this.complete.add("ok", { id });
    await this.injected.add("injected", { id });
  }
}
