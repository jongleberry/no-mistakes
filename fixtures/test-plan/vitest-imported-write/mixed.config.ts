import { extend } from "./helper";
const include = ["base.test.ts"];
extend(include);
export default { test: { include, projects: [{ test: { name: "a", include } }] } };
