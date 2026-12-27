import type { Job } from "bullmq";

export default async function processCloth(job: Job) {
  await job.log("Dyeing");
}
