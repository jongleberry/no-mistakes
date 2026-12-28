import { Queue, Worker } from "bullmq";

const queue = new Queue("default-debug");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-debug", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      this.console.debug(job.data);
  }
});
