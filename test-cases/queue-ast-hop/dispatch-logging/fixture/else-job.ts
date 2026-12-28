import { Queue, Worker } from "bullmq";

const queue = new Queue("else-job");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-job", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    await job.log("skipped");
  }
});
