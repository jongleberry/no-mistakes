import { resolve } from "node:path";

export const web = {
  "@": resolve(process.cwd(), "web"),
};

export const aliasBundle = {
  web,
  list: [{ find: "@/banner", replacement: resolve(process.cwd(), "mocks/banner-stub.tsx") }],
};
