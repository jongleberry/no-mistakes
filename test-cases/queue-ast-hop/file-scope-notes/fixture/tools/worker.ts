import { Processor, WorkerHost } from "@nestjs/bullmq";
import { Worker } from "bullmq";

@Processor("tool-reports")
export class Reports extends WorkerHost {
  async process(job: { name: string }) {
    if (job.name === "daily") return true;
  }
}

new Worker("tool-held", async (job) => {
  if (job.name === "unsent") return job.data;
});
