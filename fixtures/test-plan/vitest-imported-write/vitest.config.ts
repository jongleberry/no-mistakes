import { extend } from "./helper";
const include = ["base.test.ts"];
const result = extend(include);
export default { test: { include } };
