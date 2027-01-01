import { Queue, Worker } from "glide-mq";
import { JOB, OTHER } from "./names";

const queue = new Queue("orders");
new Worker("orders", async job => {
  switch (job.name) {
    case JOB:
    case "wrap":
    case OTHER:
      await queue.add(JOB, {}, { jobId: job.id });
      await queue.add("wrap", {}, { jobId: job.id });
      await queue.add("ship", {}, { jobId: job.id });
      break;
    default:
      await queue.add(JOB, {}, { jobId: job.id });
      await queue.add("ship", {}, { jobId: job.id });
  }
});
