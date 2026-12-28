import { Queue, Worker } from "bullmq";

const queue = new Queue("common-loop");
queue.add("send", {});
queue.add("invoice", {});
new Worker("common-loop", async (job) => {
  if (job.name === "send") return handle(job.data);
  for (const x of job.data.items) await save(x);
});
