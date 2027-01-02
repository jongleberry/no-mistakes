import { BroadcastWorker } from "./barrel";
new BroadcastWorker("events", async job => {
  if (job.name === "created") return job.data;
});
