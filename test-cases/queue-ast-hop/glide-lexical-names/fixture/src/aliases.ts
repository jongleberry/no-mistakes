import { Queue } from "glide-mq";

const queue = new Queue("alias", {});
export const emit = () => queue.add(job, {});
const alias = "ready";
const job = alias;
export function send(job: string) {
  queue.add(job, {});
}
