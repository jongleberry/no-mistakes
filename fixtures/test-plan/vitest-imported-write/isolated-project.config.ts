import { extend } from "./helper";
const include = ["base.test.ts"];
const projects = [
  { test: { name: "unit", include } },
  { test: { name: "lib", include: ["lib/**/*.test.ts"] } },
];
extend(include);
export default { test: { projects } };
