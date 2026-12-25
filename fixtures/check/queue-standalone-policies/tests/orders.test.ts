import { Queue } from "bullmq";

const testQueue = new Queue("orders-test");

export async function seedOrder(id: string) {
  await testQueue.add("create", { id });
}
