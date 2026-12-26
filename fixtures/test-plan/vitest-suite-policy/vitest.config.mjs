export default {
  test: {
    name: "unit",
    coverage: { include: ["src/**"] },
    include: ["src/*.other.ts"],
    typecheck: { include: ["src/*.test-d.ts"] },
    benchmark: { include: ["src/*.speed.ts"] },
  },
};
