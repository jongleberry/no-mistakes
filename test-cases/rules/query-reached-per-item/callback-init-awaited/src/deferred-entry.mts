import { write } from "@fixture/store";

type Callback = (id: string) => Promise<void>;

const clean = async (_id: string) => {};

async function runBatch(rows: string[], callback: Callback) {
  for (const id of rows) {
    await callback(id);
  }
}

export async function run(rows: string[]) {
  await runBatch(rows, await (Promise.resolve(clean) ?? ((id: string) => write(id))));
}

await import("./override.mjs");
