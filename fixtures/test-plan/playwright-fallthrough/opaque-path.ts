import path from "node:path";
import other from "./other";
export default {
  testDir: "e2e",
  projects: [
    { name: "custom", use: { storageState: other.join(__dirname, "auth.json") } },
    { name: "function", use: { storageState: getPath() } },
    { name: "factory", use: { storageState: getPath().join("state") } },
    { name: "dynamic", use: { storageState: path.join(__dirname, process.env.FILE) } },
  ],
};
