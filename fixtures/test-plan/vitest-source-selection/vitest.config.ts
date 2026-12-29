export default {
  test: {
    include: ["spec/**/*.test.?(c|m)[jt]s?(x)"],
    includeSource: ["src/**/*.ts"],
    exclude: ["src/ignored.ts"],
  },
}
