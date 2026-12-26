import { Queue, Worker } from "bullmq";
import { enqueueJob } from "./enqueue";

export const mail = new Queue("mail");
export const sendWelcome = (email: string) => mail.add("welcome", { email });
export const sendReceipt = (orderId: string) => enqueueJob(mail, "receipt", { orderId });

new Worker("mail", async (job) => {
  if (job.name === "welcome") return job.data.email;
  if (job.name === "receipt") return job.data.orderId;
});
