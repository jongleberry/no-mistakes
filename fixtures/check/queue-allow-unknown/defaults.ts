import { Queue } from "bullmq";

declare const retention: boolean;
export const mail = new Queue("mail", {
  defaultJobOptions: { removeOnFail: retention },
});
