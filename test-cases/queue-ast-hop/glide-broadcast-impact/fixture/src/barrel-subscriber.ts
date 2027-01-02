import { createWorker } from "./reexport-index";

createWorker("events", async (job) => job.data, {
  subscription: "barrel",
  subjects: ["orders.*"],
});
