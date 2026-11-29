import { write } from "@example/db";

declare const ids: string[];

async function runBatch(items: string[], update: (id: string) => unknown) {
  await Promise.all(items.map((id) => update(id)));
}

await runBatch(ids, (id) => write("UPDATE widgets SET ready = true WHERE id = $1", [id]));
await runBatch(ids, (id) => id.length);

const runDirect = async (items: string[], update: (id: string) => unknown) => {
  await Promise.all(items.map(update));
};

await runDirect(ids, write);
await runDirect(ids, (id) => id.length);

function mapUnrelated(items: string[], update: (id: string) => unknown) {
  return Promise.all(items.map((update) => update.length));
}

await mapUnrelated(ids, write);

await runBatch(["bounded"], write);
