export default {
  test: {
    projects: [
      {
        root: process.env.ROOT,
        test: {
          name: "app",
          include: ["tests/*.test.ts", "tests/*.unit.ts"],
          typecheck: { enabled: true, include: ["**/*.test.ts", "**/*.unit.ts"] },
          setupFiles: getSetup(),
        },
      },
    ],
  },
};
