import { setAtOne, setAtTwo } from "./helper";
const include = ["base.test.ts"];
setAtTwo(include);
setAtOne(include);
export default { test: { include } };
