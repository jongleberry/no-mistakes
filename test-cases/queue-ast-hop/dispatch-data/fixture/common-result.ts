import { Queue, Worker } from "bullmq";

const queue = new Queue("common-result");
queue.add("send", {});
queue.add("invoice", {});
new Worker("common-result", async (job) => {
  if (job.name === "send") return handle(job.data);
  const r = await save(job.data);
  return r;
});
