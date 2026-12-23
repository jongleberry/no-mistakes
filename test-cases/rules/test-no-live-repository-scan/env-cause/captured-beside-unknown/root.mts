import { it } from "vitest";
import { envAfterUnknown } from "./env-after-unknown.mjs";
import { envBeforeUnknown } from "./env-before-unknown.mjs";
import { getterAfterUnknown } from "./getter-after-unknown.mjs";
import { getterBeforeUnknown } from "./getter-before-unknown.mjs";

it("scans a captured environment root after an unknown root", () => envAfterUnknown());
it("scans a captured environment root before an unknown root", () => envBeforeUnknown());
it("scans a captured getter root after an unknown root", () => getterAfterUnknown());
it("scans a captured getter root before an unknown root", () => getterBeforeUnknown());
