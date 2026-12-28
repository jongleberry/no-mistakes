import { Queue, Worker } from "bullmq";

const queue = new Queue("tail-job");
queue.add("send", {});
queue.add("invoice", {});
new Worker("tail-job", async (job) => {
  if (job.name === "send") return send(job.data);
  await job.log("skipped");
});
