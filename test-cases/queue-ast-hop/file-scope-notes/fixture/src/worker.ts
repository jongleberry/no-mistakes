import { Processor, WorkerHost } from "@nestjs/bullmq";
import { Worker } from "bullmq";

@Processor("reports")
export class Reports extends WorkerHost {
  async process(job: { name: string }) {
    if (job.name === "daily") return true;
  }
}

new Worker("held", async (job) => {
  if (job.name === "unsent") return job.data;
});
