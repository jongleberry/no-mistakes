export default {
  test: {
    name: "web",
    include: ["src/**/*.case.ts"],
    benchmark: { include: ["src/**/*.bench.ts"] },
    typecheck: { include: ["src/**/*.test-d.ts"] },
  },
}
