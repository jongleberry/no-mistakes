import { Queue, Worker } from "bullmq";

const queue = new Queue("default-bare");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-bare", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      log("skip");
  }
});
