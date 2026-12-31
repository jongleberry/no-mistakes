import { Queue } from "glide-mq";
import { QUARTZ } from "./names";
const queue = new Queue("mineral");
const template = { name: QUARTZ };
queue.upsertJobScheduler("d", {}, template);
queue.upsertJobScheduler("e", {}, { ...template });
export function schedule(opaque) {
  queue.upsertJobScheduler("f", {}, opaque);
  queue.upsertJobScheduler("g", {}, { ...opaque });
}
