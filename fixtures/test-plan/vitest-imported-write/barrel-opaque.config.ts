import { opaque } from "./barrel";
const include = ["base.test.ts"];
const _result = opaque(include);
export default { test: { include } };
