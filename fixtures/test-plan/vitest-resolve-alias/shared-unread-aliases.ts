import { resolve } from "node:path";

declare function transform(value: string): string;
const rawMap = { "@/unused": "./mocks/card-stub.tsx" };

export const sharedUnreadAliases = [
  { find: "@/banner", replacement: resolve(process.cwd(), "mocks/banner-stub.tsx") },
  { find: /^@\/card$/i, replacement: resolve(process.cwd(), "mocks/card-stub.tsx") },
  { find: "@/custom", replacement: resolve(process.cwd(), "mocks/card-stub.tsx"), customResolver: () => null },
  { find: "@/env", replacement: process.env.MOCK_CARD ?? "" },
  ...Object.entries(rawMap).map(([find, value]) => ({ find, replacement: transform(value) })),
];
