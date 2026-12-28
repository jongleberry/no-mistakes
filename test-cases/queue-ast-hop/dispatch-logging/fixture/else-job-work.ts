import { Queue, Worker } from "bullmq";

const queue = new Queue("else-job-work");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-job-work", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    job.process(job.data);
  }
});
