import { Worker } from "bullmq";

new Worker("q", function (job) {
  const { name } = job;
  if (name !== "a") return;
});
