import { Queue, Worker } from "glide-mq";
import { JOB, UNKNOWN } from "./names";

const queue = new Queue("orders");
new Worker("orders", async job => {
  await queue.add(JOB, {}, { jobId: job.id });
  await queue.add(UNKNOWN, {}, { jobId: job.id });
  switch (job.name) {
    case "other":
      await queue.add(JOB, {}, { jobId: job.id });
  }
});
