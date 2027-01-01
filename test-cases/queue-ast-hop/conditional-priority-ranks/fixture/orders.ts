import { Queue } from "glide-mq";

const queue = new Queue("orders");
queue.add("plain", {});
queue.upsertJobScheduler("a", {}, flag
  ? { name: "rush", opts: { priority: 3 } }
  : { name: "fast", opts: { priority: 2 } });
