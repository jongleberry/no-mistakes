import { Worker } from "glide-mq";
new Worker("dual-own", async (job) => {
  if (job.name === "dual-own-live") return job.data;
});
export async function runShared(job) {
  if (job.name === "dual-shared-live") return job.data;
}
