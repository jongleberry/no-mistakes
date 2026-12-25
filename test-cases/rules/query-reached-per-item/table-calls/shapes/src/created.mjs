import { createRequire } from "node:module";

const load = createRequire(import.meta.url);
const log = load("@example/log")();
const loaders = { item: load("@example/db").read };

export async function createdRequire(ids, kind) {
  for (const id of ids) {
    log[kind](id); // reported
    await loaders[kind](id); // reported
  }
}
