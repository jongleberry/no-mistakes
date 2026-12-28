import { Queue, Worker } from "bullmq";

const queue = new Queue("before-job");
queue.add("send", {});
queue.add("invoice", {});
new Worker("before-job", async (job) => {
  await job.log("skipped");
  if (job.name === "send") return send(job.data);
});
