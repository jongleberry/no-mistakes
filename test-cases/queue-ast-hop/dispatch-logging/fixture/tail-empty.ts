import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-empty");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-empty", async (job) => {
  if (job.name === "send") return send(job.data);
});
