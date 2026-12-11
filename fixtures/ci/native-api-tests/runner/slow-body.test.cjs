const path = require("node:path");
const { installNativeApiLockTrace } = require("../../../../tests/js/native-api-lock-trace.js");

const addonPath = path.join(__dirname, "blocked-holder/locked-addon.cjs");
installNativeApiLockTrace({ addonPath });
const addon = require(addonPath);

test("injected slow body exceeds the native timing gate", async () => {
  const started = performance.now();
  await addon.checkJson(Buffer.from(JSON.stringify({ holdMs: 5_200 })));
  expect(performance.now() - started).toBeGreaterThanOrEqual(5_000);
});
