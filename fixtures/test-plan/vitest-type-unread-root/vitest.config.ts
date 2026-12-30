export default {
  root: process.env.ROOT,
  test: {
    include: ["tests/*.test.ts", "tests/*.unit.ts"],
    typecheck: { enabled: true, include: ["**/*.test.ts", "**/*.unit.ts"] },
    setupFiles: ["./setup.ts"],
  },
};
