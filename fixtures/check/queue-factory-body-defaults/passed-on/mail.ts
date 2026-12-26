import {
  createDestructuredQueue,
  createFallbackQueue,
  createMemberQueue,
  createOptionalQueue,
} from "./create-queue";

const set = { defaultJobOptions: { attempts: 3 } };
const memberSet = createMemberQueue("member-set", set);
const optionalSet = createOptionalQueue("optional-set", set);
const destructuredSet = createDestructuredQueue("destructured-set", set);
const fallback = createFallbackQueue("fallback");
const memberBare = createMemberQueue("member-bare");
const optionalBare = createOptionalQueue("optional-bare");
const destructuredBare = createDestructuredQueue("destructured-bare", { prefix: "mail" });
const fallbackReplaced = createFallbackQueue("fallback-replaced", {
  defaultJobOptions: { delay: 10 },
});

export async function send(id: string) {
  await memberSet.add("clean", { id });
  await optionalSet.add("clean", { id });
  await destructuredSet.add("clean", { id });
  await fallback.add("clean", { id });
  await memberBare.add("missing", { id });
  await optionalBare.add("missing", { id });
  await destructuredBare.add("missing", { id });
  await fallbackReplaced.add("missing", { id });
}
