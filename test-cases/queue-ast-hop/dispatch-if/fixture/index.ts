import { Queue, Worker } from "bullmq";

const queue = new Queue("mail");
queue.add("send-email", {});
queue.add("send-invoice", {});

new Worker("mail", async (job) => {
  if (job.name === "send-email") {
    await send(job);
  }
});
