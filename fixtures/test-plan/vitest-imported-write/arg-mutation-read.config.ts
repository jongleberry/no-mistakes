import { inspect } from "./helper";
const include = ["base.test.ts"];
const _result = inspect(include, include.push("added.test.ts"));
export default { test: { include } };
