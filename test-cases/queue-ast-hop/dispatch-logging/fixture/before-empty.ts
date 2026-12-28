import { Queue, Worker } from "bullmq";

const queue = new Queue("before-empty");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-empty", async (job) => {
  if (job.name === "send") return send(job.data);
});
