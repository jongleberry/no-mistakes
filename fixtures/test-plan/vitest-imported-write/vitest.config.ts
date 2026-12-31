import { extend } from "./helper";
const include = ["base.test.ts"];
const _result = extend(include);
export default { test: { include } };
