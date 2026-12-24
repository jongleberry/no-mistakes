import { Queue } from "bullmq";

export const mailQueue = new Queue("mail", {
  defaultJobOptions: {
    removeOnComplete: true,
    removeOnFail: { age: 86_400, count: 1_000 },
  },
});

export async function enqueuePending(pending: { id: string }[]) {
  for (const row of pending) {
    await mailQueue.add("send", { id: row.id });
  }
}
