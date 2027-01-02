import { createWorker } from "./reexport-ambiguous";

createWorker("events", async (job) => job.data, {
  subscription: "ambiguous-barrel",
  subjects: ["billing.*"],
});
