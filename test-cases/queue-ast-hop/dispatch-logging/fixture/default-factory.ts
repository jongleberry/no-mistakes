import { Queue, Worker } from "bullmq";

const queue = new Queue("default-factory");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-factory", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      getSink().debug(job.data);
  }
});
