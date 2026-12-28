import { Queue, Worker } from "bullmq";

const queue = new Queue("else-trace");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-trace", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    deps.log.trace(job.name);
  }
});
