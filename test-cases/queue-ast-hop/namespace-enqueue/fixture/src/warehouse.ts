import { Queue } from "bullmq";

export const parcels = new Queue("parcels");

const returns = new Queue("returns");
export default returns;
