import { Queue, Worker } from "bullmq";

const queue = new Queue("default-child-work");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-child-work", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      logger.child({ id: save(job.data) }).info("ok");
  }
});
