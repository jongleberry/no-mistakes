import { Queue } from "bullmq";
export const parcels = new Queue("parcels");
export const tags = new Set<string>();
