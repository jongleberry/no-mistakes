import path from "node:path";
import { defineConfig } from "vitest/config";
import { sharedAliases } from "./shared-aliases";

const computed = "dynamic";
const baseResolve = {
  alias: {
    "@/card": path.resolve(__dirname, "./mocks/card-stub.tsx"),
  },
};

export default defineConfig({
  test: {
    projects: [
      {
        resolve: {
          ...baseResolve,
          ...sharedAliases,
          [computed]: true,
          other() {},
          [computed + "Fn"]() {},
          alias() {},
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
