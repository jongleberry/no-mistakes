import { Queue, Worker } from "bullmq";

const queue = new Queue("common-conditional");
queue.add("send", {});
queue.add("invoice", {});
new Worker("common-conditional", async (job) => {
  if (job.name === "send") return handle(job.data);
  if (enabled) return save(job.data);
});
