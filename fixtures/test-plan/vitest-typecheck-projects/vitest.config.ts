export default {
  test: {
    projects: [
      {
        test: {
          name: "contracts",
          root: "./pkg",
          include: ["**/*.test.ts"],
          exclude: ["**/*.types.ts"],
          typecheck: {
            enabled: true,
            include: ["**/*.types.ts", "**/*.test.ts"],
            exclude: ["**/skip.*"],
          },
        },
      },
      {
        test: {
          name: "runtime",
          include: ["**/*.unit.ts"],
          typecheck: { include: ["**/*.types.ts"] },
        },
      },
    ],
  },
};
