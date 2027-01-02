import { resolve } from "node:path";

export const webAlias = {
  "@": resolve(process.cwd(), "web"),
};
