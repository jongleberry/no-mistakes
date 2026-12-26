export default {
  test: {
    coverage: { include: ["src/**/*.ts"] },
    include: ["src/*.unit.ts"],
    typecheck: { ...{ include: ["src/*.test-d.ts"] }, exclude: ["src/skip.test-d.ts"] },
    benchmark: { enabled: true, include: ["src/*.speed.ts"], exclude: ["src/skip.speed.ts"] },
  },
};
