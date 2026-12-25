import { read } from "@example/db";

const loaders: Record<string, (id: string) => Promise<unknown>> = {};
loaders.item = (id) => read(id);

export async function loadAll(ids: string[], kind: string) {
  for (const id of ids) {
    await loaders[kind](id);
  }
}

export async function control(ids: string[]) {
  for (const id of ids) {
    await read(id);
  }
}
