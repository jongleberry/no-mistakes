import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-debug");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-debug", async (job) => {
  if (job.name === "send") return send(job.data);
  this.console.debug(job.data);
});
