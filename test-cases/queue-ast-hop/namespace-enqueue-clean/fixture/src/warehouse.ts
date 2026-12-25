import { Queue } from "bullmq";

export const parcels = new Queue("parcels");
export const seen = new Set<string>();

const returns = new Queue("returns");
export default returns;
