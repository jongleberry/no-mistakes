import { Queue, Worker } from "bullmq";

const queue = new Queue("common-destructure");
queue.add("send", {});
queue.add("invoice", {});
new Worker("common-destructure", async (job) => {
  if (job.name === "send") return handle(job.data);
  const { id } = job.data;
  await save(id);
});
