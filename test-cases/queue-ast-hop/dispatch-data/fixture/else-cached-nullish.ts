import { Queue, Worker } from "bullmq";

const queue = new Queue("else-cached-nullish");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-cached-nullish", async (job) => {
  if (job.name === "send") return handle(job.data);
  else {
    return job.data.cached ?? save(job.data);
  }
});
