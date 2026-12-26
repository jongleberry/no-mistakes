import { Queue } from "bullmq";

declare const runtimeDefaults: Record<string, unknown>;

export const ordersQueue = new Queue("orders", { defaultJobOptions: runtimeDefaults });
export const cleanupQueue = new Queue("cleanup", { defaultJobOptions: runtimeDefaults });
