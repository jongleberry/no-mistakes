import { Queue, Worker } from "bullmq";

export const mail = new Queue("mail");
export const send = () => mail.add("welcome", {});

new Worker("mail", async (job) => {
  if (job.name === "welcome") return "sent";
});
