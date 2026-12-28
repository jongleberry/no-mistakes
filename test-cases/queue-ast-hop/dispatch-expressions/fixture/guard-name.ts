import { Queue, Worker } from "bullmq";

const queue = new Queue("guard-name");
queue.add("send", {});
queue.add("invoice", {});
new Worker("guard-name", async (job) => {
  if (job.name !== "send") return;
  return save(job.data);
});
