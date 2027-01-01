import { Queue, Worker } from "glide-mq";
const a = new Queue("left");
const b = new Queue("right");
new Worker("left", async job => b.addAndWait("send", job.data));
new Worker("right", async job => a.upsertJobScheduler("timer", {}, { name: "reply" }));
