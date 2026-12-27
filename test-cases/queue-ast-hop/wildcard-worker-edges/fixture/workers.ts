import { Worker } from "bullmq";

declare const handlers: Record<string, () => unknown>;

new Worker("firstbox", async (job) => {
  console.log(job.data);
});
new Worker("secondbox", async (job) => {
  console.log(job.data);
});
new Worker("mixedbox", async (job) => {
  if (job.name === "known-job") return;
  return handlers[job.name]();
});
