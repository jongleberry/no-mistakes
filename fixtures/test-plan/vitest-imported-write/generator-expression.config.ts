import { expression } from "./elements";
const include = ["base.test.ts"];
const result = expression(include);
export default { test: { include } };
