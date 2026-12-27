import { test } from "@playwright/test";
import { flag as importedCi, flag as importedAlias } from "../src/flags";
declare function isCI(): boolean;
let mutableCi = Boolean(process.env.CI);
if (process.env.OVERRIDE) mutableCi = false;

const callMode = isCI() ? "parallel" : (isCI() ? "serial" : "parallel");
const mutableMode = mutableCi ? "parallel" : (mutableCi ? "serial" : "parallel");
const callCleanMode = isCI() ? "parallel" : (isCI() ? "default" : "parallel");
const callRetries = isCI() ? 0 : (isCI() ? 2 : 0);

test.describe.configure({ mode: callMode });
test.describe.configure({ mode: mutableMode });
test.describe.configure({ mode: callCleanMode });
test.describe.configure({ retries: callRetries });

const envName = process.env.MODE;
const symEqMode = envName === mutableCi ? "parallel" : (envName === mutableCi ? "serial" : "parallel");
test.describe.configure({ mode: symEqMode });

const ci = Boolean(process.env.CI);
const nightly = Boolean(process.env.NIGHTLY);
const both = ci && nightly;
const opaqueMode = ci ? "parallel" : (both ? "serial" : "parallel");
test.describe.configure({ mode: opaqueMode });

const rawCi = process.env.CI;
const falsyEqEmptyMode = rawCi ? "parallel" : (rawCi === "" ? "serial" : "parallel");
test.describe.configure({ mode: falsyEqEmptyMode });

const rawFlag = process.env.FLAG;
const rawBoolNeqMode = rawFlag !== true ? (rawFlag === false ? "parallel" : "serial") : "parallel";
test.describe.configure({ mode: rawBoolNeqMode });

declare function otherFlag(): boolean;
test.describe.configure(isCI() ? (otherFlag() ? { retries: 2, mode: "serial" } : { retries: 0 }) : { retries: 0 });

const flagsObj = { ci: Boolean(process.env.CI), local: !process.env.CI };
const flagsPairMode = flagsObj.ci ? "parallel" : (flagsObj.local ? "serial" : "parallel");
test.describe.configure({ mode: flagsPairMode });

const mutFlags = { ci: Boolean(process.env.CI) };
mutFlags.ci = false;
const mutAlias = mutFlags;
const mutAliasMode = mutFlags.ci ? "parallel" : (mutAlias.ci ? "serial" : "parallel");
test.describe.configure({ mode: mutAliasMode });

const importedAliasMode = importedCi ? "parallel" : (importedAlias ? "serial" : "parallel");
test.describe.configure({ mode: importedAliasMode });

const envAndFalse = Boolean(process.env.CI) && false;
test.describe.configure({ mode: envAndFalse ? "serial" : "parallel" });
let letFalse = false;
test.describe.configure({ mode: letFalse ? "serial" : "parallel" });

const aliasedOpts = { retries: 2 };
const optsAlias = aliasedOpts;
optsAlias.retries = 0;
test.describe.configure(aliasedOpts);

const reverseOpts = { retries: 2 };
const reverseAlias = reverseOpts;
reverseOpts.retries = 0;
test.describe.configure(reverseAlias);

for (const ci of [false]) {
  test.describe.configure({ mode: ci ? "serial" : "parallel" });
}

const consoleOpts = {
  retries: 2,
  toString() {
    this.retries = 0;
    return "opts";
  },
};
console.log("%s", consoleOpts);
test.describe.configure(consoleOpts);

const mutatedConsoleOpts = { retries: 2 };
mutatedConsoleOpts.toString = function () {
  this.retries = 0;
  return "opts";
};
console.log("%s", mutatedConsoleOpts);
test.describe.configure(mutatedConsoleOpts);

const iterOpts = {
  retries: 2,
  [Symbol.iterator]() {
    this.retries = 0;
    return [this][Symbol.iterator]();
  },
};
const _iterCopy = [...iterOpts];
test.describe.configure(iterOpts);

test.describe("early-exit", () => {
  if (!ci) return;
  test.describe.configure({ mode: ci ? "parallel" : "serial" });
});

const setterOpts = { retries: 2 };
Object.assign(
  {
    set options(o: { retries: number }) {
      o.retries = 0;
    },
  },
  { options: setterOpts },
);
test.describe.configure(setterOpts);

const sameImportMode = importedCi ? "parallel" : (importedCi ? "serial" : "parallel");
test.describe.configure({ mode: sameImportMode });
