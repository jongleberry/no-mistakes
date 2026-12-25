import { read } from "@example/db";

const loaders: Record<string, (id: string) => unknown> = {};
loaders.item = (id) => read(id);

export async function allowedFile(ids: string[], kind: string) {
  for (const id of ids) await loaders[kind](id);
}
