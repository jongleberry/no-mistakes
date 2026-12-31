import { addAtIndex, extend } from "./helper";
const other = ["unrelated.test.ts"];
const include = ["base.test.ts"];
extend(other);
const _result = addAtIndex(include);
export default { test: { include } };
