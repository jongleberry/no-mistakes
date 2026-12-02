const path = require("node:path");
const { installNativeApiLockTrace } = require("../../../../../tests/js/native-api-lock-trace.js");

const addonPath = path.join(__dirname, "locked-addon.cjs");
installNativeApiLockTrace({ addonPath });
const addon = require(addonPath);

let holderPromise;

describe("nested lock suite", () => {
  test("long lock holder request", () => {
    holderPromise = addon.checkJson(
      Buffer.from(JSON.stringify({ root: "fixtures/oversized-holder", manualRelease: true })),
    );
  });

  test("blocked request crosses budget behind holder", async () => {
    const timer = setTimeout(() => addon.releaseHolder(), 5_100);
    try {
      await addon.checkJson(
        Buffer.from(JSON.stringify({ root: "fixtures/tiny-waiter", holdMs: 50 })),
      );
      await holderPromise;
    } finally {
      clearTimeout(timer);
    }
  });
});
