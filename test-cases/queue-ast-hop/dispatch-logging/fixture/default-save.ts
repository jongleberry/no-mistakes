import { Queue, Worker } from "bullmq";

const queue = new Queue("default-save");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-save", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      save(job.data);
  }
});
