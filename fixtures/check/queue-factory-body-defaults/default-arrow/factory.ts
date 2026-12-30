import { Queue } from "bullmq";

export default (name: string) => new Queue(name, { defaultJobOptions: { attempts: 3 } });
