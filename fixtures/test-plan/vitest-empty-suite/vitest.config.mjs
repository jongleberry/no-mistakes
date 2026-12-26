export default {
  test: {
    coverage: { include: ["src/**"] },
    include: ["src/*.unit.ts"],
    typecheck: { enabled: true, include: [] },
    benchmark: { enabled: true, include: [] },
  },
};
