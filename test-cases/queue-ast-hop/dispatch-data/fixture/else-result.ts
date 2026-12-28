import { Queue, Worker } from "bullmq";

const queue = new Queue("else-result");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-result", async (job) => {
  if (job.name === "send") return handle(job.data);
  else {
    const r = await save(job.data);
    return r;
  }
});
