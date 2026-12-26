import { createKeepingQueue, createOpenQueue, createOrderedQueue } from "./create-queue";

const plain = createKeepingQueue("plain", { defaultJobOptions: { removeOnComplete: true } });
const other = createKeepingQueue("other", {
  defaultJobOptions: { attempts: 3, removeOnComplete: true },
});
const bounded = createOpenQueue("bounded", { defaultJobOptions: { removeOnFail: 100 } });
const ordered = createOrderedQueue("ordered");

export async function send(id: string) {
  await plain.add("reported at the body", { id });
  await other.add("reported at the body", { id });
  await bounded.add("clean", { id });
  await ordered.add("clean", { id });
}
