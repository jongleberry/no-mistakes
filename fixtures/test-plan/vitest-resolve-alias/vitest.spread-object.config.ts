import path from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig } from "vitest/config";

const baseAliases = {
  "@/card": fileURLToPath(new URL("./mocks/card-stub.tsx", import.meta.url)),
  "@/banner": path.resolve(__dirname, "./mocks/banner-stub.tsx"),
};

export default defineConfig({
  test: {
    projects: [
      {
        resolve: {
          alias: {
            ...baseAliases,
            "@lib/": path.resolve(__dirname, "./mocks/lib/"),
          },
        },
        test: {
          name: "aliased",
          include: ["aliased/**/*.test.ts"],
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
