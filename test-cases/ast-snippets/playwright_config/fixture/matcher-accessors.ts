export default {
  testMatch: "**/*.pw.ts",
  ...{
    get testMatch() { return "**/*.pw.ts"; },
    get testIgnore() { return "**/skip/**"; },
  },
};
