import { inspectPure } from "./helper";
const include = ["base.test.ts"];
const _result = inspectPure(include, import.meta.hot);
export default { test: { include } };
