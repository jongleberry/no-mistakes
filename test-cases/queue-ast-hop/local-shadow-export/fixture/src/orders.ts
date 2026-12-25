import { Queue } from "bullmq";

export const ordersQueue = new Queue("orders", { defaultJobOptions: { attempts: 5 } });
