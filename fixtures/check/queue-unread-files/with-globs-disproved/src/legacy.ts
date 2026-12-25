import { Queue, Worker } from "bullmq";
import { emailQueue, parcelQueue, refundQueue } from "./queues";

export const legacyOrders = new Queue("orders", {
  defaultJobOptions: { attempts: 3, removeOnComplete: 100, removeOnFail: 100 },
});
export const legacyStock = new Queue("stock");

export const pack = (id: string, priority: number) => parcelQueue.add("pack", { id }, { priority });
export const send = (name: string, id: string) => emailQueue.add(name, { id });
export const refund = (id: string) => refundQueue.add("refund", { id });

export const orderWorker = new Worker("orders", async () => {});
export const parcelWorker = new Worker("parcels", async () => {});
export const stockWorker = new Worker("stock", async () => {});
export const retries = [1, 2;
