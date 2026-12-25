import { Queue } from "bullmq";

export const mailQueue = new Queue("mail", {
  defaultJobOptions: { removeOnComplete: false, removeOnFail: 100 },
});

export async function sendReceipt(id: string) {
  await mailQueue.add("receipt", { id });
}

export async function retryReceipt(id: string) {
  const job = await mailQueue.getJob(id);
  if ((await job?.getState()) === "failed") {
    await mailQueue.add("receipt", { id }, { priority: 1 });
  }
}
