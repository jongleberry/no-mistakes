import { filterRest } from "./helper";
const include = ["base.test.ts"];
const _result = filterRest(include);
export default { test: { include } };
