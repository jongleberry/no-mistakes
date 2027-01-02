import { Queue } from "bullmq";

export class Jobs {
  static q = new Queue("done", { defaultJobOptions: { attempts: 3 } });
  retry = new Queue("retry");
}
export const jobs = new Jobs();
