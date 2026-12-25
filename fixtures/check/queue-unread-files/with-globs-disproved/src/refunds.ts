import { Worker } from "bullmq";

export const refundWorker = new Worker("refunds", async (job) => {
  switch (job.name) {
    case "refund":
      return job.data.id;
  }
});
