import { Queue, Worker } from "bullmq";

const queue = new Queue("else-unknown");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-unknown", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    sink.warn(job.data);
  }
});
