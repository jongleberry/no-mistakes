export default {
  name: "birch",
  testDir: "e2e",
  testMatch: process.env.PIPIT_MATCH,
  use: { storageState: "session.json" },
};
