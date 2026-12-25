import { Queue } from "bullmq";

const defaultJobOptions = { removeOnComplete: 100, removeOnFail: 100 };

export const emailQueue = new Queue("emails", { defaultJobOptions });
export const invoiceQueue = new Queue("invoices", { defaultJobOptions });
export const orderQueue = new Queue("orders");
export const parcelQueue = new Queue("parcels", { defaultJobOptions });
export const receiptQueue = new Queue("receipts", { defaultJobOptions });
export const refundQueue = new Queue("refunds", { defaultJobOptions });
