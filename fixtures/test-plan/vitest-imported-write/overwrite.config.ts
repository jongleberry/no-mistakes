import { overwrite } from "./helper";
const include = ["base.test.ts"];
const result = overwrite(include);
export default { test: { include } };
