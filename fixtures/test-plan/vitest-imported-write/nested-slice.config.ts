import { useSlice } from "./elements";
const include = ["base.test.ts"];
const items = [include];
useSlice(items);
export default { test: { include } };
