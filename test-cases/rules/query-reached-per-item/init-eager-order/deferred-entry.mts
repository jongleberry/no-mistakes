import { write } from "@fixture/store";

async function batch(rows, callback) {
  for (const id of rows) await callback(id);
}

async function start() {
  await Promise.resolve();
  const clean = async () => {};
  return batch(["a", "b"], await (Promise.resolve(clean) ?? ((id) => write(id))));
}

start();
