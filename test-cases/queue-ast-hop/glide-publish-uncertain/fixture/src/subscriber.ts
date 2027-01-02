import { createWorker } from "./missing";

createWorker("events", async (job) => {
  switch (job.name) {
    case "created":
      return job.data;
  }
});
