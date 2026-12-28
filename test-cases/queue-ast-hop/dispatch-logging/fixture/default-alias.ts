import { Queue, Worker } from "bullmq";

const queue = new Queue("default-alias");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-alias", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      const data = job.data;
      log(data);
  }
});
