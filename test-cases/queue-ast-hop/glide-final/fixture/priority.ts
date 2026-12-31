import { Queue } from "glide-mq";
import { Queue as Bull } from "bullmq";
const glide = new Queue("glide");
glide.add("plain", {});
glide.upsertJobScheduler("repeat", {}, { name: "ranked", opts: { priority: 1 } });
const bull = new Bull("bull");
bull.add("plain", {});
bull.upsertJobScheduler("repeat", {}, { name: "ranked", opts: { priority: 1 } });
