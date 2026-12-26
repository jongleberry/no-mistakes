import {
  createAssignedQueue,
  createDelayedQueue,
  createHelperQueue,
  createMergedQueue,
  createPrefixedQueue,
  createRenamedBareQueue,
  createSpreadQueue,
  createWrittenQueue,
} from "./create-queue";

const kept = {
  defaultJobOptions: { delay: 5, removeOnComplete: true, removeOnFail: false },
};

const assigned = createAssignedQueue("assigned-kept", kept);
const written = createWrittenQueue("written-kept", kept);
const helped = createHelperQueue("helped-kept", kept);
const merged = createMergedQueue("merged-kept", kept);
const spread = createSpreadQueue("spread-kept", kept);
const prefixed = createPrefixedQueue("prefixed-kept", kept);
const delayed = createDelayedQueue("delayed-kept", kept);
const renamed = createRenamedBareQueue("renamed-bare");

export async function send(id: string) {
  await assigned.add("not judged", { id });
  await written.add("not judged", { id });
  await helped.add("not judged", { id });
  await merged.add("missing", { id });
  await spread.add("missing", { id });
  await prefixed.add("missing", { id });
  await delayed.add("not judged", { id });
  await renamed.add("missing", { id });
}
