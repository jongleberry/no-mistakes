import { Queue, Worker } from "bullmq";

const queue = new Queue("common-field");
queue.add("send", {});
queue.add("invoice", {});
new Worker("common-field", async (job) => {
  if (job.name === "send") return handle(job.data);
  return save(job.data.id);
});
