import { useSpread } from "./elements";
const include = ["base.test.ts"];
const items = [include];
useSpread(items);
export default { test: { include } };
