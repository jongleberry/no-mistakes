import { Queue } from "glide-mq";

const queue = new Queue("orders");
const template = flag ? { name: "pack" } : { name: "pack" };
queue.upsertJobScheduler("a", {}, template); queue.upsertJobScheduler("b", {}, template);
queue.add("rush", {}, { priority: 3 });
queue.add("fast", {}, { priority: 2 });
