import { BroadcastWorker } from "glide-mq";
new BroadcastWorker("events", async job => { if (job.name === "created") return true; });
