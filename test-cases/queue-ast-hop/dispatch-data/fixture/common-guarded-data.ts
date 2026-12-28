import { Queue, Worker } from "bullmq";

const queue = new Queue("common-guarded-data");
queue.add("send", {});
queue.add("invoice", {});
new Worker("common-guarded-data", async (job) => {
  if (job.name === "send") return handle(job.data);
  return job.data.ready && job.data.value;
});
