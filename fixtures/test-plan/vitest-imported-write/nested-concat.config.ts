import { useConcat } from "./elements";
const include = ["base.test.ts"];
const items = [include];
useConcat(items);
export default { test: { include } };
