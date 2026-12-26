export default {
  test: {
    include: ["web/src/*.check.ts"] as const,
    exclude: ["web/src/skipped.test.ts"] satisfies string[],
    coverage: { include: ["web/src/**"] },
  },
};
