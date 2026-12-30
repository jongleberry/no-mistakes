export default {
  test: {
    include: ["**/*.test.ts", "**/*.spec.ts", "**/__tests__/**/*.ts"],
    exclude: ["excluded.test.ts"],
    typecheck: { enabled: true, include: ["**/*.test.ts", "**/*.test-d.ts"] },
    setupFiles: ["./setup.ts"],
    globalSetup: ["./global.ts"],
  },
};
