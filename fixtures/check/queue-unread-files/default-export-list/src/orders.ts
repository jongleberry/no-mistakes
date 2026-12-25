import { Queue } from "bullmq";
import { default as queueName } from "./barrel";

const queue = new Queue(queueName);

export async function send() {
  await queue.add("ship", {});
}
