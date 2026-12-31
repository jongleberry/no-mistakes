import { Worker } from "glide-mq";
new Worker("linked", async job => {
  if (job.name === "reachable") return job.data;
});
