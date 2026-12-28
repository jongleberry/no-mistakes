import { Queue, Worker } from "bullmq";

const queue = new Queue("common-guard-call");
queue.add("send", {});
queue.add("invoice", {});
new Worker("common-guard-call", async (job) => {
  if (job.name === "send") return handle(job.data);
  return save(job.data) && job.data.ready;
});
