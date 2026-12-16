const { install } = await import("./writer.mjs");
install();
import { write } from "@fixture/store";

const clean = async (_id: string) => {};

export const registry = {
  cb: Promise.resolve(clean) ?? ((id: string) => write(id)),
};
