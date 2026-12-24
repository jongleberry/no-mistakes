import { defineConfig, defineProject } from "vitest/config";
import { web } from "./presets/web";

export default defineConfig(({ mode }) => {
  const reporters = mode === "ci" ? ["github-actions"] : ["default"];
  const lib = {
    test: { name: "lib", include: ["lib/**/*.test.ts"], reporters },
  };
  const others = [lib];
  return {
    test: {
      projects: [
        defineProject({
          define: { __MODE__: JSON.stringify(mode) },
          test: { name: "unit", include: ["src/**/*.test.ts"], retry: mode === "ci" ? 2 : 0 },
        }),
        ...others,
        web,
      ],
    },
  };
});
