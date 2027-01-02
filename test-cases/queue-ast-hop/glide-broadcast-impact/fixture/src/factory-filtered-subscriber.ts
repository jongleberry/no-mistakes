import { createWorker } from "./worker-factory";

createWorker("events", async (job) => job.data, {
  subscription: "factory-filtered",
  subjects: ["orders.*"],
});
