import { Queue, Worker } from "bullmq";

const queue = new Queue("else-short-circuit");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-short-circuit", async (job) => {
  if (job.name === "send") return handle(job.data);
  else {
    return enabled && save(job.data);
  }
});
