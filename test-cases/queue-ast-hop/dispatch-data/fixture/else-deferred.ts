import { Queue, Worker } from "bullmq";

const queue = new Queue("else-deferred");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-deferred", async (job) => {
  if (job.name === "send") return handle(job.data);
  else {
    const later = () => save(job.data);
  }
});
