import { Queue, Worker } from "bullmq";

const queue = new Queue("common-cached-or");
queue.add("send", {});
queue.add("invoice", {});
new Worker("common-cached-or", async (job) => {
  if (job.name === "send") return handle(job.data);
  return job.data.cached || save(job.data);
});
