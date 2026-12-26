import { Worker } from "bullmq";

export const ordersWorker = new Worker("orders", async (job) => {
  switch (job.name) {
    case "place":
    case "retry":
    case "explicit":
      return;
  }
});

export const cleanupWorker = new Worker("cleanup", async (job) => {
  if (job.name === "prune") return;
});
