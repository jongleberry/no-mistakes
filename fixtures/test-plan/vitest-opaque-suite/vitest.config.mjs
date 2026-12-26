export default {
  test: {
    include: ["src/*.unit.ts"],
    typecheck: { ...globalThis.typeOptions },
    benchmark: process.env.BENCH ? { include: ["src/*.speed.ts"] } : undefined,
  },
};
