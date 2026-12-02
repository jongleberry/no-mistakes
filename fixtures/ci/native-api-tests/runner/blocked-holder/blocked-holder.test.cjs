const path = require("node:path");
const { setTimeout: delay } = require("node:timers/promises");
const { installNativeApiLockTrace } = require("../../../../../tests/js/native-api-lock-trace.js");

const addonPath = path.join(__dirname, "locked-addon.cjs");
installNativeApiLockTrace({ addonPath });
const addon = require(addonPath);

let holderPromise;

test("long lock holder request", async () => {
  holderPromise = addon.checkJson(
    Buffer.from(JSON.stringify({ root: "fixtures/oversized-holder", holdMs: 4_900 })),
  );
  await delay(50);
});

test("blocked request crosses budget behind holder", async () => {
  await addon.checkJson(Buffer.from(JSON.stringify({ root: "fixtures/tiny-waiter", holdMs: 250 })));
  await holderPromise;
});
