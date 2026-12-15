import { checkTimeouts } from "./validators.mts";

const matchers = {
  testMatch: "**/*.smoke.ts",
  testIgnore: "**/ignored/**",
};

checkTimeouts(matchers);

export default {
  ...matchers,
  testDir: "./tests",
  projects: [{ name: "chromium" }],
  use: { baseURL: process.env.BASE_URL },
};
