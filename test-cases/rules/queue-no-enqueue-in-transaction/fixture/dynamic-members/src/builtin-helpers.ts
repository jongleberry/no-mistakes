import { beginTransaction } from "@sample/transactions";
import { send } from "./broken";

function invokeDynamicCallback(callbacks: Record<string, (value: string) => string>, key: string) {
  return globalThis.Array.from(["job"], callbacks[key]);
}

function invokeBrokenImport() {
  send("job");
}

export async function checkHelpers(
  callbacks: Record<string, (value: string) => string>,
  key: string,
  receiver: Promise<{ run: () => void }>,
) {
  const tx = await beginTransaction();
  invokeDynamicCallback(callbacks, key);
  invokeBrokenImport();
  (await receiver).run();
  await tx.commit();
}
