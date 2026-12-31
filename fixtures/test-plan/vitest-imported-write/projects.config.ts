import { extend } from "./helper";
const include = ["base.test.ts"];
extend(include);
export default { test: { projects: [{ test: { name: "a", include } }] } };
