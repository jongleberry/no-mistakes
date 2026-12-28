import { Queue, Worker } from "bullmq";

const queue = new Queue("before-job-work");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-job-work", async (job) => {
  job.process(job.data);
  if (job.name === "send") return send(job.data);
});
