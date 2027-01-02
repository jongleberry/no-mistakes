import { createWorker } from "./reexport-star";

createWorker("events", async (job) => job.data, {
  subscription: "star-barrel",
  subjects: ["inventory.*"],
});
