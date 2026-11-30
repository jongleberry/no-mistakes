import { beginTransaction } from "@sample/transactions";
import { enqueue } from "@sample/jobs";
import { format } from "@sample/format";
import { dispatch } from "./missing-provider";

declare function register(value: unknown): void;
declare function loadCallbacks(): { send: () => void };

function dispatchThroughMissingProvider() {
  dispatch("job");
}

function formatThroughExternalModule() {
  format("job");
}

function inspectFactoryMember() {
  Array.from(["job"], loadCallbacks().send);
}

function inspectConditionalMember(flag: boolean) {
  const callbacks = flag ? { send: enqueue } : { send: format };
  Array.from(["job"], callbacks.send);
}

function inspectMissingMember() {
  const callbacks = { clean: () => "job" };
  register(callbacks["optional"]);
}

export async function useUnresolvedHelpers(flag: boolean) {
  const tx = await beginTransaction();
  dispatchThroughMissingProvider();
  formatThroughExternalModule();
  inspectFactoryMember();
  inspectConditionalMember(flag);
  inspectMissingMember();
  await tx.commit();
}
