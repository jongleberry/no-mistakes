import { write } from "@fixture/store";

declare const useOverride: boolean;

if (useOverride) {
  await import("./override.mjs");
}

const clean = async (_id: string) => {};

export const registry = {
  cb: Promise.resolve(clean) ?? ((id: string) => write(id)),
};
