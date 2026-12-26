import {
  createConstantQueue,
  createDestructuredQueue,
  createImportedQueue,
  createInlineQueue,
  createMergedQueue,
  createReassignedQueue,
} from "./create-queue";

const unnamed = createInlineQueue(process.env.QUEUE_NAME!);
const named = createInlineQueue("named");
const passedUndefined = createInlineQueue("passed-undefined", undefined);
const constant = createConstantQueue("constant");
const destructured = createDestructuredQueue("destructured");
const imported = createImportedQueue("imported");
const replaced = createInlineQueue("replaced", { prefix: "mail" });
const destructuredReplaced = createDestructuredQueue("destructured-replaced", {
  defaultJobOptions: { delay: 10 },
});
const reassigned = createReassignedQueue("reassigned");
const merged = createMergedQueue("merged");

export async function send(id: string) {
  await unnamed.add("clean", { id });
  await named.add("clean", { id });
  await passedUndefined.add("clean", { id });
  await constant.add("clean", { id });
  await destructured.add("clean", { id });
  await imported.add("not judged", { id });
  await reassigned.add("not judged", { id });
  await merged.add("not judged", { id });
  await replaced.add("missing", { id });
  await destructuredReplaced.add("missing", { id });
}
