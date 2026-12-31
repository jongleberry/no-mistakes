import { Worker } from "glide-mq";
new Worker("print", async job => {
  if (job.name === "routed") return job.data;
});
