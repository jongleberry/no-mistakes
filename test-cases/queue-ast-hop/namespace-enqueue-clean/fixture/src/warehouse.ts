import { Queue } from "bullmq";

export const parcels = new Queue("parcels");
export const seen = new Set<string>();
