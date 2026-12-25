import { cleanTable, settings } from "./ns-callback-state";

async function each(ids: string[], fn: (id: string) => Promise<unknown>) {
  for (const id of ids) {
    await fn(id);
  }
}

export async function run(ids: string[], kind: string) {
  await each(ids, settings.load); // finding
  await each(ids, settings.trim);
  for (const id of ids) {
    cleanTable[kind](id);
  }
}
