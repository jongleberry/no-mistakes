import { Queue, Worker } from "bullmq";

const queue = new Queue("common-union");
queue.add("send", {});
queue.add("invoice", {});
queue.add("retry", {});
new Worker("common-union", async (job) => {
  if (job.name === "send") return handle(job.data);
  if (job.name === "send" || job.name === "retry") return job.id;
});
