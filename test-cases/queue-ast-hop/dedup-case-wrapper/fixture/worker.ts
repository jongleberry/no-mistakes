import { Queue, Worker } from "glide-mq";
import { JOB, OTHER, makeEnqueue } from "./lib";

export const queue = new Queue("orders");
new Worker("orders", async job => {
  const send = makeEnqueue({ name: JOB });
  switch (job.name) {
    case OTHER:
      await send({}, { jobId: job.id });
      break;
    case JOB:
      await send({}, { jobId: job.id });
  }
});
