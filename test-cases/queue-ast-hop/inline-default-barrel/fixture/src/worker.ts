import { Worker } from "bullmq";

new Worker("parcels", async (job) => {
  if (job.name === "ship") return;
});
