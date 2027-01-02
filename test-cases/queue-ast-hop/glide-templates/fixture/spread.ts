import { Queue } from "glide-mq";

const queue = new Queue("spread");
export function schedule(args, rest) {
  queue.upsertJobScheduler(...args);
  queue.upsertJobScheduler("a", ...rest);
  queue.upsertJobScheduler("b", {}, ...rest);
  queue.upsertJobScheduler("c", {}, { name: "spreadNamed" }, ...rest);
}
