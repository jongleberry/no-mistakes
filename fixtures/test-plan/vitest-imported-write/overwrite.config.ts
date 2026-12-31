import { overwrite } from "./helper";
const include = ["base.test.ts"];
const _result = overwrite(include);
export default { test: { include } };
