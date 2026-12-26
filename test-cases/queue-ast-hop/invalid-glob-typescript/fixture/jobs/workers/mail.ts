import { Worker } from "bullmq";

export const worker = new Worker("mail", async (job) => job.data.orderId);
