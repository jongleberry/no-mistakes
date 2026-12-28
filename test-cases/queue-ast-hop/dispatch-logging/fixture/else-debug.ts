import { Queue, Worker } from "bullmq";

const queue = new Queue("else-debug");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-debug", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    this.console.debug(job.data);
  }
});
