import { createWorker } from "./factory";
import { Queue } from "glide-mq";
createWorker("jobs", async job => { if (job.name === "work") return true; });
const jobs = new Queue("jobs");
jobs.add("work", {});
