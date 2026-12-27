import { test } from "@playwright/test";
import { remoteOptions } from "../src/configure-options";

const retryOpts = { retries: 2 };
const retryCount = 2;
const serialOpts = { mode: "serial" as const };
const serialMode = "serial" as const;
const mutated = { retries: 0 };
mutated.retries = 2;
const args: [{ retries?: number }] = [{ retries: 2 }];

test.describe.configure(retryOpts);
test.describe.configure({ retries: retryCount });
test.describe.configure(serialOpts);
test.describe.configure({ mode: serialMode });
test.describe.configure(remoteOptions);
test.describe.configure(mutated);
test.describe.configure(...args);

const ci = Boolean(process.env.CI);
const ciRetries = ci ? 2 : 0;
test.describe.configure(ci ? { retries: ciRetries } : { retries: 0 });

const mutatedReset = { retries: 2 };
mutatedReset.retries = 0;
test.describe.configure(mutatedReset);

test.describe.configure({ mode: "serial", retries: 2, ...remoteOptions });

const condMutated = { retries: 2 };
if (process.env.CI) condMutated.retries = 0;
test.describe.configure(condMutated);

const assignReset = { retries: 2 };
Object.assign(assignReset, { retries: 0 });
test.describe.configure(assignReset);

const defineReset = { retries: 2 };
Object.defineProperty(defineReset, "retries", { value: 0 });
test.describe.configure(defineReset);

const reflectReset = { retries: 2 };
Reflect.set(reflectReset, "retries", 0);
test.describe.configure(reflectReset);

const dynamicKey = "retries";
const dynamicReset: Record<string, number> = { retries: 2 };
dynamicReset[dynamicKey] = 0;
test.describe.configure(dynamicReset);

const guardedReset = { retries: 2 };
if (ci) guardedReset.retries = 0;
test.describe.configure(ci ? guardedReset : { retries: 0 });

function resetHelper(o: { retries: number }) {
  o.retries = 0;
}
const helperReset = { retries: 2 };
resetHelper(helperReset);
test.describe.configure(helperReset);

function identityHelper<T>(o: T): T {
  return o;
}
const returnedAliasBase = { retries: 2 };
const returnedAlias = identityHelper(returnedAliasBase);
returnedAlias.retries = 0;
test.describe.configure(returnedAliasBase);

const capturedReturnBase = { retries: 2 };
function getCapturedOpts() {
  return capturedReturnBase;
}
const capturedAlias = getCapturedOpts();
capturedAlias.retries = 0;
test.describe.configure(capturedReturnBase);

const nestedAssignBase = { retries: 2 };
const nestedAssignBox = { nestedAssignBase };
const nestedAssignCopy = Object.assign({}, nestedAssignBox);
nestedAssignCopy.nestedAssignBase.retries = 0;
test.describe.configure(nestedAssignBase);

const boxMemberBase = { retries: 2 };
const boxMemberHolder = { opts: boxMemberBase };
resetHelper(boxMemberHolder.opts);
test.describe.configure(boxMemberBase);
