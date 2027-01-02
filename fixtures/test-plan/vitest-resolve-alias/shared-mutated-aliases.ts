import { resolve } from "node:path";

export const mutatedAliases = [
  { find: "@/banner", replacement: resolve(process.cwd(), "mocks/banner-stub.tsx") },
];
mutatedAliases.push({ find: "@/card", replacement: resolve(process.cwd(), "mocks/card-stub.tsx") });
