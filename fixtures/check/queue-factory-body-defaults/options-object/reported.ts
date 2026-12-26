import {
  createComputedQueue,
  createGetterQueue,
  createMethodQueue,
  createSharedQueue,
  createTwiceQueue,
} from "./create-queue";

const bare = { defaultJobOptions: { delay: 5 } };

const computed = createComputedQueue("computed-bare", bare);
const getter = createGetterQueue("getter-bare", bare);
const method = createMethodQueue("method-bare", bare);
const shared = createSharedQueue("shared-bare", bare);
const twice = createTwiceQueue("twice-bare", bare);

export async function send(id: string) {
  await computed.add("not judged", { id });
  await getter.add("not judged", { id });
  await method.add("missing", { id });
  await shared.add("missing", { id });
  await twice.add("not judged", { id });
}
