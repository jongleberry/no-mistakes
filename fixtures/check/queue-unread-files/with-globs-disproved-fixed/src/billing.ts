import { Worker } from "bullmq";
import { invoiceQueue, receiptQueue } from "./queues";

export const invoiceWorker = new Worker("invoices", async (job) => {
  await receiptQueue.add("print", { id: job.data.id });
});

export const receiptWorker = new Worker("receipts", async (job) => {
  await invoiceQueue.add("bill", { id: job.data.id });
});
