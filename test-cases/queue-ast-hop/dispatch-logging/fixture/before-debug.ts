import { Queue, Worker } from "bullmq";

const queue = new Queue("before-debug");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-debug", async (job) => {
  this.console.debug(job.data);
  if (job.name === "send") return send(job.data);
});
