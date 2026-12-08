const { defineConfig } = require("vitest/config");
const compiledNative = process.env.NO_MISTAKES_TEST_NAPI_ADDON_PATH?.endsWith(".node");
const listingNative = process.env.NO_MISTAKES_VITEST_LIST === "1";

module.exports = defineConfig({
  test: {
    globals: true,
    // Native environment access must see each compiled worker's private runtime directory.
    pool: "forks",
    // Each native process owns a Rayon pool; overlap would time competing pools.
    fileParallelism: !compiledNative || listingNative,
    // Isolation is off for every non-native run and for `vitest list`, so files in one worker share module evaluation. That is safe because those tests do not keep a private module registry and do not depend on file order. Native addon runs keep isolation so each file owns its runtime directory. Separate workers still do not share process.env or module hooks.
    isolate: Boolean(compiledNative && !listingNative),
    // Loaded CI shards exceed the 5s default (typed programs, compiled API); policy caps this at 30s.
    testTimeout: 30_000,
    hookTimeout: 30_000,
    setupFiles: ["tests/js/setup.js"],
    include: [
      "packages/*/scripts/*.test.js",
      "packages/eslint-plugin-no-mistakes/test/**/*.test.mjs",
      "tests/js/**/*.test.js",
      "packages/no-mistakes/test-timeout-policy/*.test.mjs",
    ],
    coverage: {
      provider: "v8",
      include: ["packages/**/*.{js,mjs,cjs}", ".github/scripts/**/*.mts"],
      exclude: [
        "packages/**/*.test.{js,mjs,cjs}",
        "packages/**/test/**",
        "packages/**/bench/**",
        "packages/**/fixtures/**",
        "packages/no-mistakes/scripts/api-tests/**",
        "packages/no-mistakes/scripts/*test-helpers*.js",
        "packages/no-mistakes/scripts/fixture-relative-path.js",
        "packages/*/vitest.config.js",
        ".github/scripts/**/*.test.mts",
        ".github/scripts/fixtures/**",
        ".github/scripts/vitest-native-api.config.mts",
      ],
      reporter: ["lcov"],
    },
  },
});
