import { inspectPure } from "./helper";
const include = ["base.test.ts"];
const _result = inspectPure(include, process.env[include.push("added.test.ts")]);
export default { test: { include } };
