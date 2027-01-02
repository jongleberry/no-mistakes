import { Queue, Worker } from "glide-mq";
const queue = new Queue("orders");
let replaced = new Queue("orders");
replaced = new Queue("orders");
new Worker("orders", async job => {
  switch (job.name) {
    case dynamic.PACK:
      await queue.add("pack", {}, { jobId: job.id });
  }
  await replaced.add("pack", {}, { jobId: job.id });
});
