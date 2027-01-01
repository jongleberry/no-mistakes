export default {
  testDir: "e2e",
  use: { ...(process.env.CI && { storageState: "conditional.json" }) },
};
