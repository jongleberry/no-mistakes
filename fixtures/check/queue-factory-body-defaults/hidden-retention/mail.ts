import {
  createBoundedQueue,
  createConditionalQueue,
  createForwardingQueue,
  createMergedQueue,
  createRestQueue,
  createTernaryQueue,
} from "./create-queue";

const conditional = createConditionalQueue("conditional");
const ternary = createTernaryQueue("ternary");
const rest = createRestQueue("rest", { prefix: "mail" });
const merged = createMergedQueue("merged", { defaultJobOptions: { attempts: 3 } });
const forwarding = createForwardingQueue("forwarding", { prefix: "mail" });
const bounded = createBoundedQueue("bounded");

export async function send(id: string) {
  await conditional.add("reported at the queue", { id });
  await ternary.add("reported at the queue", { id });
  await rest.add("reported at the queue", { id });
  await merged.add("reported at the queue", { id });
  await forwarding.add("reported at the queue", { id });
  await bounded.add("clean", { id });
}
