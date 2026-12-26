export default {
  test: {
    coverage: { include: ["src/**/*.ts"] },
    include: ["test/*.test.ts"],
    typecheck: { enabled: true, exclude: ["modes/skip.test-d.ts"] },
    benchmark: { include: ["modes/*.speed.ts"], exclude: ["modes/skip.speed.ts"] },
  },
};
