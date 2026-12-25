import { createQueue } from "@shop/jobs";

export const invoicesQueue = createQueue("invoices", { attempts: 3 ;
