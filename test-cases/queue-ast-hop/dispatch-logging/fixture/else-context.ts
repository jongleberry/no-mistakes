import { Queue, Worker } from "bullmq";

const queue = new Queue("else-context");
queue.add("send", {});
queue.add("invoice", {});
new Worker("else-context", async (job) => {
  if (job.name === "send") return send(job.data);
  else {
    ctx.log.info(job.name);
  }
});
