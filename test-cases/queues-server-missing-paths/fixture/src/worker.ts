import { Worker } from "bullmq";

export const worker = new Worker("mail", async (job) => {
  if (job.name === "sendDigest") {
    return job.data;
  }
});
