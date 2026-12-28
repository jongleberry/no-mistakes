import { Queue, Worker } from "bullmq";

const queue = new Queue("else-debug");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-debug", async (job) => {
  if (job.name === "send") return handle(job.data);
  else {
    if (debug) log("x");
    return save(job.data);
  }
});
