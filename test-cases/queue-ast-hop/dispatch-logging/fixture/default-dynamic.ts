import { Queue, Worker } from "bullmq";

const queue = new Queue("default-dynamic");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-dynamic", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      deps[key].info(job.data);
  }
});
