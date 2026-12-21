function resolveSetup() {
  return "./setup/dynamic.ts";
}

module.exports = {
  projects: [
    {
      displayName: "dynamic-owner",
      rootDir: "packages/dynamic",
      roots: ["<rootDir>/src"],
      setupFilesAfterEnv: [resolveSetup()],
    },
    {
      displayName: "static-sibling",
      rootDir: "packages/static",
      setupFilesAfterEnv: ["<rootDir>/setup/static.ts"],
    },
  ],
};
