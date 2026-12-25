import { Queue } from "bullmq";

export const admin = new Queue("parcels", { defaultJobOptions: { attempts: 5 } });
