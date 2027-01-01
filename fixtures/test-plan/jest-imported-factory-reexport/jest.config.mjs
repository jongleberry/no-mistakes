import { makeConfig } from "./barrel.mjs";
export default makeConfig({
  setupFilesAfterEnv: ["<rootDir>/setup/after.js"],
});
