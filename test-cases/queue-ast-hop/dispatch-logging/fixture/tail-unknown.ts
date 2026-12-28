import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-unknown");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-unknown", async (job) => {
  if (job.name === "send") return send(job.data);
  sink.warn(job.data);
});
