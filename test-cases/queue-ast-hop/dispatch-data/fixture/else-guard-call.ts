import { Queue, Worker } from "bullmq";

const queue = new Queue("else-guard-call");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-guard-call", async (job) => {
  if (job.name === "send") return handle(job.data);
  else {
    return save(job.data) && job.data.ready;
  }
});
