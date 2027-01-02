import { defineConfig } from "vitest/config";
import { sharedUnreadAliases } from "./shared-unread-aliases";

declare function makeAliasA(): { find: string; replacement: string };
declare function makeAliasB(): { find: string; replacement: string };

export default defineConfig({
  test: {
    projects: [
      {
        resolve: {
          alias: [
            ...sharedUnreadAliases,
            makeAliasA(), makeAliasB(),
            { find: /^@\/late$/i, replacement: "./mocks/card-stub.tsx" },
          ],
        },
        test: {
          name: "aliased",
          include: ["aliased/**/*.test.ts"],
        },
      },
      {
        resolve: {
          alias: [...sharedUnreadAliases],
        },
        test: {
          name: "ordered",
          include: ["ordered/**/*.test.ts"],
        },
      },
    ],
  },
});
