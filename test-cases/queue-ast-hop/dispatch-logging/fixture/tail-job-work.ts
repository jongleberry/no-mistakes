import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-job-work");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-job-work", async (job) => {
  if (job.name === "send") return send(job.data);
  job.process(job.data);
});
