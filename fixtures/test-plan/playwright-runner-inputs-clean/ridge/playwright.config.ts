const hooks = ["./first.ts", "./last.ts"];

export default {
  name: "ridge",
  testDir: "e2e",
  globalSetup: hooks,
  globalTeardown: "./after.ts",
};
