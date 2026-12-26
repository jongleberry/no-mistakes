import { test } from "@playwright/test";
import { flag as importedCi } from "../src/flags";

const ci = Boolean(process.env.CI);
const mode = ci ? "parallel" : (ci ? "serial" : "parallel");
const invertedMode = ci ? "parallel" : (!ci ? "parallel" : "serial");
const retries = ci ? 0 : (ci ? 2 : 0);

test.describe.configure({ mode });
test.describe.configure({ mode: invertedMode });
test.describe.configure({ retries });

const envName = process.env.MODE;
const strictStrMode = envName === "ci" ? "parallel" : (envName === "ci" ? "serial" : "parallel");
const strictBoolMode = ci === true ? "parallel" : (ci === true ? "serial" : "parallel");
const strictNullMode = envName === null ? "parallel" : (envName === null ? "serial" : "parallel");
const strictUndefMode = envName === undefined ? "parallel" : (envName === undefined ? "serial" : "parallel");
const strictZeroMode = envName === 0 ? "parallel" : (envName === 0 ? "serial" : "parallel");
const strictNumMode = envName === 1 ? "parallel" : (envName === 1 ? "serial" : "parallel");
const strictDiffStrMode = envName === "ci" ? (envName === "dev" ? "serial" : "parallel") : "parallel";
const strictReversedMode = "ci" === envName ? "parallel" : ("ci" === envName ? "serial" : "parallel");
const strictNeqMode = envName !== "ci" ? "parallel" : (envName !== "ci" ? "serial" : "parallel");

test.describe.configure({ mode: strictStrMode });
test.describe.configure({ mode: strictBoolMode });
test.describe.configure({ mode: strictNullMode });
test.describe.configure({ mode: strictUndefMode });
test.describe.configure({ mode: strictZeroMode });
test.describe.configure({ mode: strictNumMode });
test.describe.configure({ mode: strictDiffStrMode });
test.describe.configure({ mode: strictReversedMode });
test.describe.configure({ mode: strictNeqMode });

const local = !ci;
const localRetries = local ? 1 : 0;
test.describe.configure(ci ? { retries: localRetries } : { retries: 0 });
const localMode = local ? "serial" : "parallel";
test.describe.configure(ci ? { mode: localMode } : { mode: "parallel" });
const doubleNeg = !local;
test.describe.configure(ci ? { mode: doubleNeg ? "parallel" : "serial" } : { mode: "parallel" });
const inverseBranchMode = local ? "parallel" : (ci ? "parallel" : "serial");
test.describe.configure({ mode: inverseBranchMode });

const constFalse = false;
const constEnv = "local";
const constParallelMode = constFalse ? "serial" : "parallel";
const constNotFalseMode = !constFalse ? "parallel" : "serial";
const constStrMode = "" ? "serial" : "parallel";
const constZeroMode = 0 ? "serial" : "parallel";
const constNullMode = null ? "serial" : "parallel";
const constUndefMode = undefined ? "serial" : "parallel";
const constTruthyMode = "x" ? "parallel" : "serial";
const constNumMode = 1 ? "parallel" : "serial";
const constEqMode = constEnv === "ci" ? "serial" : "parallel";
const constNeqMode = constEnv !== "ci" ? "parallel" : "serial";
test.describe.configure({ mode: constParallelMode });
test.describe.configure({ mode: constNotFalseMode });
test.describe.configure({ mode: constStrMode });
test.describe.configure({ mode: constZeroMode });
test.describe.configure({ mode: constNullMode });
test.describe.configure({ mode: constUndefMode });
test.describe.configure({ mode: constTruthyMode });
test.describe.configure({ mode: constNumMode });
test.describe.configure({ mode: constEqMode });
test.describe.configure({ mode: constNeqMode });

const constNotBool = !false;
const constNotEqMode = constNotBool === true ? "parallel" : "serial";
test.describe.configure({ mode: constNotEqMode });

const bangCi = !!process.env.CI;
const bangCiMode = bangCi === true ? "parallel" : (process.env.CI === "true" ? "serial" : "parallel");
const bangCiReverseMode = process.env.CI === "true" ? (bangCi === true ? "parallel" : "serial") : "parallel";
const boolCiVsEnvMode = ci === true ? "parallel" : (process.env.CI === "true" ? "serial" : "parallel");
const bangCiNonBoolMode = bangCi === "true" ? "serial" : "parallel";
const truthyVsEmptyMode = process.env.CI ? (process.env.CI === "" ? "serial" : "parallel") : "parallel";
const boolNeqMode = ci !== true ? (ci === false ? "parallel" : "serial") : "parallel";
const localVsCiMode = ci ? (local === false ? "parallel" : "serial") : "parallel";
const isCi = envName === "ci";
const nestedStrictEqMode = isCi ? "parallel" : (isCi === true ? "serial" : "parallel");
test.describe.configure({ mode: bangCiMode });
test.describe.configure({ mode: bangCiReverseMode });
test.describe.configure({ mode: boolCiVsEnvMode });
test.describe.configure({ mode: bangCiNonBoolMode });
test.describe.configure({ mode: truthyVsEmptyMode });
test.describe.configure({ mode: boolNeqMode });
test.describe.configure({ mode: localVsCiMode });
test.describe.configure({ mode: nestedStrictEqMode });

test.describe.configure(constFalse ? { retries: 2, mode: "serial" } : { retries: 0, mode: "parallel" });
test.describe.configure(ci ? (local ? { retries: 2, mode: "serial" } : { retries: 0, mode: "parallel" }) : { retries: 0, mode: "parallel" });
test.describe.configure({ ...(constFalse && { retries: 2, mode: "serial" }) });

const flags = { ci: Boolean(process.env.CI) };
const alias = flags;
const aliasFlagMode = flags.ci ? "parallel" : (alias.ci ? "serial" : "parallel");
test.describe.configure({ mode: aliasFlagMode });

const { env: envObj } = process;
const { CI: destructuredCi } = process.env;
const envAlias = process.env;
const envDestructMode = envObj.CI ? "parallel" : (process.env.CI ? "serial" : "parallel");
const envLeafMode = destructuredCi ? "parallel" : (envAlias.CI ? "serial" : "parallel");
test.describe.configure({ mode: envDestructMode });
test.describe.configure({ mode: envLeafMode });

const sameImportMode = importedCi ? "parallel" : (importedCi ? "serial" : "parallel");
test.describe.configure({ mode: sameImportMode });

const constBoolCall = Boolean(false);
const constBoolCallMode = constBoolCall ? "serial" : "parallel";
const constBoolCallEqMode = constBoolCall === true ? "serial" : "parallel";
test.describe.configure({ mode: constBoolCallMode });
test.describe.configure({ mode: constBoolCallEqMode });

const falseAndEnv = false && Boolean(process.env.CI);
const trueOrEnv = true || Boolean(process.env.CI);
const nullCoalesceFalse = null ?? false;
const strCoalesceEnv = "x" ?? Boolean(process.env.CI);
test.describe.configure({ mode: falseAndEnv ? "serial" : "parallel" });
test.describe.configure({ mode: trueOrEnv ? "parallel" : "serial" });
test.describe.configure({ mode: nullCoalesceFalse ? "serial" : "parallel" });
test.describe.configure({ mode: strCoalesceEnv ? "parallel" : "serial" });

const nanMode = NaN ? "serial" : "parallel";
const infMode = Infinity ? "parallel" : "serial";
test.describe.configure({ mode: nanMode });
test.describe.configure({ mode: infMode });
