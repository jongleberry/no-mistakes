import { Queue, Worker } from "glide-mq";
import { JOB, OTHER, ALIAS, UNKNOWN } from "./names";
import { enqueue } from "./lib";
const queue = new Queue("orders");
new Worker("orders", async job => {
  switch (job.name) {
    case OTHER:
      await enqueue(queue, JOB, { jobId: job.id });
      break;
    case ALIAS:
      await enqueue(queue, JOB, { jobId: job.id });
      break;
  }
  switch (job.name) {
    case UNKNOWN:
      await enqueue(queue, JOB, { jobId: job.id });
  }
});
