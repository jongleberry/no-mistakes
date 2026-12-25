import { Queue } from "bullmq";

export const mailQueue = new Queue("mail", {
  defaultJobOptions: { attempts: 3, removeOnComplete: true, removeOnFail: 100 },
});

export async function sendReceipt(id: string) {
  await mailQueue.add("receipt", { id }, { priority: 1 });
}

export async function sendNewsletter(id: string) {
  await mailQueue.add("newsletter", { id });
}
