import { Worker } from "bullmq";

export const mailWorker = new Worker("mail", async (job) => {
  if (job.name === "send") return job.data;
});
