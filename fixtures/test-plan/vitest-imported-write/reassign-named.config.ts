import { reassignNamed } from "./uses";
const include = ["base.test.ts"];
reassignNamed(include);
export default { test: { include } };
