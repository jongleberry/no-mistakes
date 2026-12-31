import { opaque } from "./helper";
const include = ["base.test.ts"];
const result = opaque(include);
export default { test: { include } };
