import { Queue, Worker } from "bullmq";

const queue = new Queue("literal-common");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("literal-common", async (job) => {
  if (job.name === "send-email") return send(job.data);
  await save(job.data);
});
