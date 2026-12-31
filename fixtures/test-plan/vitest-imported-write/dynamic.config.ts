import { dynamic } from "./helper";
const include = ["base.test.ts"];
const result = dynamic(include);
export default { test: { include } };
