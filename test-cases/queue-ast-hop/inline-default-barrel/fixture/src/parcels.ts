import { Queue } from "bullmq";

export default new Queue("parcels", { defaultJobOptions: { attempts: 5 } });
