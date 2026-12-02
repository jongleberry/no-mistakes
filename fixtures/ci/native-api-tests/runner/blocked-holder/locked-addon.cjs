"use strict";

const { setTimeout: delay } = require("node:timers/promises");

let chain = Promise.resolve();
let released = false;
let pendingRelease = null;

function releaseHolder() {
  released = true;
  if (pendingRelease) {
    const resolve = pendingRelease;
    pendingRelease = null;
    resolve();
  }
}

function checkJson(input) {
  const parsed = JSON.parse(input.toString("utf8"));
  const run = chain.then(async () => {
    if (parsed.manualRelease) {
      if (!released) {
        await new Promise((resolve) => {
          pendingRelease = resolve;
        });
      }
      released = false;
    } else {
      await delay(Number(parsed.holdMs || 50));
    }
    return Buffer.from(JSON.stringify({ ok: true }));
  });
  chain = run.catch(() => {});
  return run;
}

const addon = { checkJson };
Object.defineProperty(addon, "releaseHolder", { value: releaseHolder });

module.exports = addon;
