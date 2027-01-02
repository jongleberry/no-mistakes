import { mapIndexed } from "./helper";
const include = ["base.test.ts"];
const _result = mapIndexed(include);
export default { test: { include } };
