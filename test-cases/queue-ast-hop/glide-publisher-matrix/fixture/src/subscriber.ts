import { BroadcastWorker } from "./lib";
new BroadcastWorker("owned", async job => {
  if (job.name === "owned") return job.data;
});
