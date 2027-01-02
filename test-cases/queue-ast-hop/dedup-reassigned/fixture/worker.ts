import { Queue, Worker } from "glide-mq";

let queue = new Queue("orders");
queue = new Queue("other");
new Worker("orders", async job => {
  await queue.add("pack", {}, { jobId: job.id });
});
