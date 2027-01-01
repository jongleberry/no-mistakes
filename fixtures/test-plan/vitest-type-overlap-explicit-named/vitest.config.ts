export default {
  test: {
    projects: [
      {
        test: {
          name: "labels",
          include: ["**/*.test.ts", "**/*.spec.ts", "**/__tests__/**/*.ts"],
          exclude: ["excluded.test.ts"],
          typecheck: { enabled: true, include: ["**/*.test.ts", "**/*.test-d.ts"] },
          setupFiles: getSetup(),
          globalSetup: ["./global.ts"],
        },
      },
    ],
  },
};
