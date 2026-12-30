import path from "node:path";
export default {
  testDir: "../e2e",
  use: { storageState: path.join(__dirname, "auth.json") },
};
