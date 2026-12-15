import { write } from "@fixture/store";

await Promise.resolve();

const clean = async (_id: string) => {};

export const registry = {
  cb: Promise.resolve(clean) ?? ((id: string) => write(id)),
};
