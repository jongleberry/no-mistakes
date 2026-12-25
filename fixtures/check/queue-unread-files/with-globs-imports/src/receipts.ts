import { Queue, Worker } from "bullmq";

export const receiptsQueue = new Queue("receipts");

export const printReceipt = (id: string) => receiptsQueue.add("print", { id }, { attempts: 2 });

export const receiptsWorker = new Worker("receipts", "./processors/receipts.ts");
