import { useJoin } from "./elements";
const include = ["base.test.ts"];
const items = [include];
useJoin(items);
export default { test: { include } };
