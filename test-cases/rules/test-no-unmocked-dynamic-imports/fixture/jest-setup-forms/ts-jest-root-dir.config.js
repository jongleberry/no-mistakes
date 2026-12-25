module.exports = {
  ...sharedConfig(),
  setupFilesAfterEnv: ["<rootDir>/jest.setup.js"],
  transform: { "^.+\\.ts$": ["ts-jest", { tsconfig: { rootDir: "src" } }] },
};
