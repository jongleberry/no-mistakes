import { Queue, Worker } from "bullmq";

export const mail = new Queue("mail");
export const sendWelcome = (email: string) => mail.add("welcome", { email });
export const worker = new Worker("mail", async (job) => {
  if (job.name === "welcome") {
    console.log(job.data.email);
  }
});
