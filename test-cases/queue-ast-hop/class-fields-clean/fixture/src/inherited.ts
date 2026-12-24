// The call through the inherited field is not read, so the worker is not judged.
import { Queue, Worker } from "bullmq";

export class BaseReports {
  protected queue = new Queue("reports", {
    defaultJobOptions: { removeOnComplete: true, removeOnFail: true },
  });
}

export class Reports extends BaseReports {
  build(id: string) {
    return this.queue.add("build", { id });
  }
}

new Worker("reports", async (job) => {
  if (job.name === "build") return job.data.id;
});
