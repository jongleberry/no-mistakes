import { Queue, Worker } from "bullmq";

export const unrelatedBull = new Queue("unrelated-bull");

new Worker("unrelated-bull", async (job) => {
  if (job.name === "order.reexport") {
    return "ok";
  }
});
