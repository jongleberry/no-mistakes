import { addWithCount } from "./helper";
const include = ["base.test.ts"];
const _result = addWithCount(include, include.push("added.test.ts"));
export default { test: { include } };
