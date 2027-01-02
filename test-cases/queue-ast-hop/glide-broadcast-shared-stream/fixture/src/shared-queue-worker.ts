import { Worker } from "glide-mq";

new Worker("shared", async (job) => job.data);
