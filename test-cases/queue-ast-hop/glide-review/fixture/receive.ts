import { Worker } from "glide-mq";
new Worker("linked", async job => {
  if (job.name === "nestedLink") return job.data;
  if (job.name === "maybeTimer") return job.data;
  if (job.name === "timer") return job.data;
  if (job.name === "wait") return job.data;
  if (job.name === "reachable") return job.data;
});
