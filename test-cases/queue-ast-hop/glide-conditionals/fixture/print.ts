import { Worker } from "glide-mq";
new Worker("print", async job => { if (job.name === "route") return job.data; });
