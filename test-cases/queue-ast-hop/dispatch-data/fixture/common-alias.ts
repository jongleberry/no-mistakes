import { Queue, Worker } from "bullmq";

const queue = new Queue("common-alias");
queue.add("send", {});
queue.add("invoice", {});
new Worker("common-alias", async (job) => {
  if (job.name === "send") return handle(job.data);
  const data = job.data;
  return save(data);
});
