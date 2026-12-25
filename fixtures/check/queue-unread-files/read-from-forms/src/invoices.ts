import { Queue } from "bullmq";
import { INVOICES } from "./legacy/queue-name";

const invoiceQueue = new Queue(INVOICES);

export const bill = (id: string) => invoiceQueue.add("bill", { id });
