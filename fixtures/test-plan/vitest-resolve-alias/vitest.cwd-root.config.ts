import { resolve } from "node:path";
import { defineConfig } from "vitest/config";
import { webAlias } from "./shared-web-alias";

export default defineConfig({
  test: {
    projects: [
      {
        resolve: {
          alias: {
            ...webAlias,
            "@/banner": resolve(process.cwd(), "mocks/banner-stub.tsx"),
          },
        },
        test: {
          name: "ordered",
          include: ["ordered/**/*.test.ts"],
        },
      },
      {
        test: {
          name: "unit",
          include: ["unit/**/*.test.ts"],
        },
      },
    ],
  },
});
