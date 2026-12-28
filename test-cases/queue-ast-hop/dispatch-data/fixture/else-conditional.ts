import { Queue, Worker } from "bullmq";

const queue = new Queue("else-conditional");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-conditional", async (job) => {
  if (job.name === "send") return handle(job.data);
  else {
    if (enabled) return save(job.data);
  }
});
