export default {
  test: {
    include: ["src/**/*.test.ts"],
    exclude: ["src/skip.test.ts"],
    setupFiles: ["./setup.ts"],
    globalSetup: ["./global.ts"],
    benchmark: { include: ["src/**/*.bench.ts"] },
  },
};
