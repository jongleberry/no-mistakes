import { Queue, Worker } from "bullmq";

const queue = new Queue("default-computed");
queue.add("send", {});
queue.add("invoice", {});
new Worker("default-computed", async (job) => {
  switch (job.name) {
    case "send":
      return send(job.data);
    default:
      ctx["logger"]["log"](job.name);
  }
});
