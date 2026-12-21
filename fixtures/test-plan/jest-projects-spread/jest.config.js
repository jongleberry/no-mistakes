import shared from "./shared";
import { runtime } from "./runtime";

export default {
  projects: [
    {
      ...shared,
      displayName: "alpha",
      rootDir: "alpha",
      testMatch: ["**/*.test.ts"],
      moduleNameMapper: { "^@alias/(.*)$": "<rootDir>/$1" },
    },
    {
      ...runtime,
      displayName: "beta",
      rootDir: "beta",
      testMatch: ["**/*.test.ts"],
      moduleNameMapper: { "^@alias/(.*)$": "<rootDir>/$1" },
    },
  ],
};
