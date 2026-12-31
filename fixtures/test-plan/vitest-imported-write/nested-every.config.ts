import { useEvery } from "./elements";
const include = ["base.test.ts"];
const items = [include];
useEvery(items);
export default { test: { include } };
