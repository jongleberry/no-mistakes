import { conditional } from "./helper";
const include = ["base.test.ts"];
const _result = conditional(include, include);
export default { test: { include } };
