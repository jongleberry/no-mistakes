import { Queue, Worker } from "bullmq";

const queue = new Queue("common-deferred");
queue.add("send", {});
queue.add("invoice", {});
new Worker("common-deferred", async (job) => {
  if (job.name === "send") return handle(job.data);
  const later = () => save(job.data);
});
