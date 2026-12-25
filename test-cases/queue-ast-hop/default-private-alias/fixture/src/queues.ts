import { Queue } from "bullmq";

export const orders = new Queue("orders");
