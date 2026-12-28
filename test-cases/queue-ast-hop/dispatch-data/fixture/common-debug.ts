import { Queue, Worker } from "bullmq";

const queue = new Queue("common-debug");
queue.add("send", {});
queue.add("invoice", {});
new Worker("common-debug", async (job) => {
  if (job.name === "send") return handle(job.data);
  if (debug) log("x");
  return save(job.data);
});
