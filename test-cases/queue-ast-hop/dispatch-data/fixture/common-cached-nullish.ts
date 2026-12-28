import { Queue, Worker } from "bullmq";

const queue = new Queue("common-cached-nullish");
queue.add("send", {});
queue.add("invoice", {});
new Worker("common-cached-nullish", async (job) => {
  if (job.name === "send") return handle(job.data);
  return job.data.cached ?? save(job.data);
});
