import { reflectSet } from "./uses";
const include = ["base.test.ts"];
reflectSet(include);
export default { test: { include } };
