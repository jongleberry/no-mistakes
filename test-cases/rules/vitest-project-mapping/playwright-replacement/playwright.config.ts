declare function overrides(mode?: string): object;
export default {
  projects: [{ testDir: "e2e", testMatch: "**/*.spec.ts", testIgnore: [] }],
  ...overrides(process.env.MODE),
};
