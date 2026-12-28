import { Queue, Worker } from "bullmq";

const queue = new Queue("else-union");
queue.add("send", {});
queue.add("invoice", {});
queue.add("retry", {});
new Worker("else-union", async (job) => {
  if (job.name === "send") return handle(job.data);
  else {
    if (job.name === "send" || job.name === "retry") return job.id;
  }
});
