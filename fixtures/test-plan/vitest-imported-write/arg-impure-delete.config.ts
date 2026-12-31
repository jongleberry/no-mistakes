import { inspectPure } from "./helper";
const include = ["base.test.ts"];
const _result = inspectPure(include, delete include[0]);
export default { test: { include } };
