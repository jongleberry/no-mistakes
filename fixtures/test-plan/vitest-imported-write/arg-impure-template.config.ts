import { inspectPure } from "./helper";
const include = ["base.test.ts"];
const _result = inspectPure(include, `${include.push("added.test.ts")}`);
export default { test: { include } };
