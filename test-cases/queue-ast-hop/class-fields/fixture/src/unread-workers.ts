import { Worker } from "bullmq";

new Worker("unread-inherited", async (job) => {
  if (job.name === "inherited-job") return job.data;
});

new Worker("unread-public", async (job) => {
  if (job.name === "public-job") return job.data;
});

new Worker("unread-getter", async (job) => {
  if (job.name === "getter-job") return job.data;
});

new Worker("unread-static", async (job) => {
  if (job.name === "static-job") return job.data;
});

new Worker("unread-flow", async (job) => {
  if (job.name === "flow-parent") return job.data;
  if (job.name === "flow-unsent") return job.data;
});

new Worker("control-const", async (job) => {
  if (job.name === "control-const-unsent") return job.data;
});

new Worker("control-both", async (job) => {
  if (job.name === "control-both-unsent") return job.data;
});
