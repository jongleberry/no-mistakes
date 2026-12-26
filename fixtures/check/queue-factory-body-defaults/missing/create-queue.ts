import { Queue } from "bullmq";

export function createBareQueue(name: string) {
  return new Queue(name, { connection: {} });
}
