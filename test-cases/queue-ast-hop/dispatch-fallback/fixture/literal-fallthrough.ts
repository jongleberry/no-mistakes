import { Queue, Worker } from "bullmq";

const queue = new Queue("literal-fallthrough");
queue.add("send-email", {});
queue.add("send-digest", {});
queue.add("send-invoice", {});
new Worker("literal-fallthrough", async (job) => {
  switch (job.name) {
    default:
    case "send-email":
      return save(job.data);
  }
});
