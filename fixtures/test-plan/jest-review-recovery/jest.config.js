import base from "./base.js";
const local = { setupFilesAfterEnv: ["./old.js"], globalTeardown: missing() };
export default {
  ...base,
  ...local,
  rootDir: __dirname,
  setupFiles: ["./new.js"],
  setupFilesAfterEnv: [],
  globalSetup: "./new.js",
  globalTeardown: "./new.js",
  moduleNameMapper: { "^theme$": "@app/theme" },
};
