import {
  createBoundedQueue,
  createFixedQueue,
  createKeepingQueue,
  createMergedQueue,
  createPartialQueue,
} from "./create-queue";
import { redis } from "./redis";

const bounded = createBoundedQueue("bounded", redis);
const merged = createMergedQueue("merged");
const fixed = createFixedQueue("fixed", { defaultJobOptions: { removeOnFail: false } });
const partial = createPartialQueue("partial", redis);
const keeping = createKeepingQueue("keeping", redis);
const overridden = createMergedQueue("overridden", {
  defaultJobOptions: { removeOnFail: false },
});

export async function send(id: string) {
  await bounded.add("clean", { id });
  await merged.add("clean", { id });
  await fixed.add("clean", { id });
  await partial.add("unset", { id });
  await keeping.add("kept", { id });
  await overridden.add("kept", { id });
}
