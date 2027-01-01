import { httpHelper } from "./http-helper";
import { Worker } from "glide-mq";
new Worker("alpha", async (job) => {
  if (job.name === "own") return job.data;
  if (job.name === "bulk") return job.data;
  if (job.name === "wait") return job.data;
  if (job.name === "scheduled") return job.data;
  if (job.name === "flow-child") return job.data;
  if (job.name === "http") return httpHelper(job.data);
});
