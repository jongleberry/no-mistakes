import { Queue, Worker } from "bullmq";

const queue = new Queue("else-loop");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-loop", async (job) => {
  if (job.name === "send") return handle(job.data);
  else {
    for (const x of job.data.items) await save(x);
  }
});
