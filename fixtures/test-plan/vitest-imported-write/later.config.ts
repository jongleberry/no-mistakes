import { addTests } from "./helper";
const root = ".";
const include = ["base.test.ts"];
const _result = addTests(root, include);
export default { root, test: { include } };
