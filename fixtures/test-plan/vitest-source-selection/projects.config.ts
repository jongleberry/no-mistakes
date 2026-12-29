export default {
  test: {
    include: ["spec/**/*.test.?(c|m)[jt]s?(x)"],
    projects: [{ extends: true, test: { includeSource: ["src/**/*.ts"] } }],
    exclude: ["src/ignored.ts"],
  },
}
