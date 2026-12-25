import { Queue } from "bullmq";

export const orders = new Queue("orders");
export const invoices = new Queue("invoices");
