import { Queue } from "bullmq";

const email = new Queue("email");
export default email;
export const orders = new Queue("orders");
export const invoices = new Queue("invoices");
export const seen = new Set<string>();
