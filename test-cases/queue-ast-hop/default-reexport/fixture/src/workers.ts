import { Worker } from "bullmq";

export const riderWorker = new Worker("riders", async (job) => {
  switch (job.name) {
    case "assign":
      return;
  }
});
