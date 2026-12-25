import { Worker } from "bullmq";

export const listedWorker = new Worker("listed", async (job) => {
  switch (job.name) {
    case "pack":
      return;
  }
});
