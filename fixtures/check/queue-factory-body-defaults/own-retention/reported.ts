import { createKeepingQueue, createOpenQueue, createOrderedQueue } from "./create-queue";

const completed = createKeepingQueue("completed", {
  defaultJobOptions: { removeOnComplete: false },
});
const open = createOpenQueue("open");
const replaced = createOrderedQueue("replaced", {
  defaultJobOptions: { removeOnComplete: true, removeOnFail: false },
});

export async function send(id: string) {
  await completed.add("reported at the queue", { id });
  await open.add("reported at the queue", { id });
  await replaced.add("reported at the queue", { id });
}
