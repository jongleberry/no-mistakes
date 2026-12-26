import {
  createAssignedQueue,
  createDelayedQueue,
  createHelperQueue,
  createMergedQueue,
  createPrefixedQueue,
  createRenamedQueue,
  createSpreadQueue,
  createWrittenQueue,
} from "./create-queue";

const set = { defaultJobOptions: { attempts: 3, removeOnComplete: true, removeOnFail: 100 } };

const assigned = createAssignedQueue("assigned", set);
const written = createWrittenQueue("written", set);
const helped = createHelperQueue("helped", set);
const merged = createMergedQueue("merged", set);
const spread = createSpreadQueue("spread", set);
const prefixed = createPrefixedQueue("prefixed", set);
const delayed = createDelayedQueue("delayed", set);
const renamed = createRenamedQueue("renamed");

export async function send(id: string) {
  await assigned.add("clean", { id });
  await written.add("clean", { id });
  await helped.add("clean", { id });
  await merged.add("clean", { id });
  await spread.add("clean", { id });
  await prefixed.add("clean", { id });
  await delayed.add("clean", { id });
  await renamed.add("clean", { id });
}
