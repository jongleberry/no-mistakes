import path from "node:path";

export const sharedAliases = [
  { find: "@/card", replacement: path.resolve(__dirname, "./mocks/card-stub.tsx") },
  { find: "@/banner", replacement: path.resolve(__dirname, "./mocks/banner-stub.tsx") },
  { find: "@lib/", replacement: path.resolve(__dirname, "./mocks/lib/") },
];
