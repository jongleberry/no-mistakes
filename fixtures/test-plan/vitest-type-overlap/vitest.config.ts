export default {
  test: {
    exclude: ["excluded.test.ts"],
    typecheck: { enabled: true, include: ["**/*.test.ts", "**/*.test-d.ts"] },
    setupFiles: ["./setup.ts"],
    globalSetup: ["./global.ts"],
  },
};
