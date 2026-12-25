import { Worker } from "bullmq";
export const w = new Worker("jobs", async (job) => {
  switch (job.name) {
    case "ship":
      return 1;
    case "restock":
      return 2;
  }
});
