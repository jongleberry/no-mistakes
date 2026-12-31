import { extendNamed } from "./named-export";
const include = ["base.test.ts"];
const _result = extendNamed(include);
export default { test: { include } };
