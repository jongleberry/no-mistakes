import {
  createComputedQueue,
  createGetterQueue,
  createMethodQueue,
  createSharedQueue,
  createTwiceQueue,
} from "./create-queue";

const set = { defaultJobOptions: { attempts: 3 } };

const computed = createComputedQueue("computed", set);
const getter = createGetterQueue("getter", set);
const method = createMethodQueue("method", set);
const shared = createSharedQueue("shared", set);
const twice = createTwiceQueue("twice", set);

export async function send(id: string) {
  await computed.add("clean", { id });
  await getter.add("clean", { id });
  await method.add("clean", { id });
  await shared.add("clean", { id });
  await twice.add("clean", { id });
}
