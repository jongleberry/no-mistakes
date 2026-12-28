import { Queue, Worker } from "bullmq";

const queue = new Queue("default-context");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-context", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      ctx.log.info(job.name);
  }
});
