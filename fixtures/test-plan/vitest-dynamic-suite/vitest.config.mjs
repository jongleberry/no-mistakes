export default {
  test: {
    coverage: { include: ["src/**"] },
    include: ["src/*.unit.ts"],
    typecheck: { enabled: true, include: process.env.TYPES ? ["src/*.type.ts"] : [] },
    benchmark: { enabled: true, include: ["src/*.speed.ts"], exclude: process.env.SKIP ? ["src/skip*"] : [] },
  },
};
