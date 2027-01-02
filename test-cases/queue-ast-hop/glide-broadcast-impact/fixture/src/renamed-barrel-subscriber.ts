import { makeOrderWorker as createWorker } from "./reexport-renamed";

createWorker("events", async (job) => job.data, {
  subscription: "renamed-barrel",
  subjects: ["billing.*"],
});
