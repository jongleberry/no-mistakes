export default {
  test: {
    projects: [
      {
        test: {
          name: "labels",
          exclude: ["excluded.test.ts"],
          typecheck: { enabled: true, include: ["**/*.test.ts", "**/*.test-d.ts"] },
          setupFiles: getSetup(),
          globalSetup: ["./global.ts"],
        },
      },
    ],
  },
};
