"use strict";

const { setTimeout: delay } = require("node:timers/promises");

let chain = Promise.resolve();

function checkJson(input) {
  const parsed = JSON.parse(input.toString("utf8"));
  const holdMs = Number(parsed.holdMs || 50);
  const run = chain.then(async () => {
    await delay(holdMs);
    return Buffer.from(JSON.stringify({ ok: true }));
  });
  chain = run.catch(() => {});
  return run;
}

module.exports = { checkJson };
