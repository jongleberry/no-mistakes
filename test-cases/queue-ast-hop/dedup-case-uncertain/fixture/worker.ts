import { Queue, Worker } from "glide-mq";

const queue = new Queue("orders");
new Worker("orders", async job => {
  switch (job.name) {
    case choose():
      break;
    case pick():
      await queue.add("pack", {}, { jobId: job.id });
      break;
    default:
      await queue.add("pack", {}, { jobId: job.id });
  }
});
