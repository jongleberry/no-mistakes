import { Worker } from "bullmq";

export const worker = new Worker("mail", async (job) => {
  if (job.name === "sendReceipt") {
    return job.data.orderId;
  }
});
