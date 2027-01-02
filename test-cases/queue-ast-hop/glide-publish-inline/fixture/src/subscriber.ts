import { BroadcastWorker } from "glide-mq";

new BroadcastWorker("orders", async (job) => job.data);
