import { Queue, Worker } from "glide-mq";
import { JOB, OTHER, ALIAS, UNKNOWN } from "./names";

const queue = new Queue("orders");
new Worker("orders", async job => {
  switch (job.name) {
    case OTHER:
      await queue.addAndWait(JOB, {}, { jobId: job.id });
      break;
    case ALIAS:
      await queue.addAndWait(JOB, {}, { jobId: job.id });
      break;
  }
  switch (job.name) {
    case UNKNOWN:
      await queue.addAndWait(JOB, {}, { jobId: job.id });
  }
});
