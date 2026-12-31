import { useSpread } from "./elements";
const items = [{ test: { include: ["base.test.ts"] } }];
useSpread(items);
export default { test: { projects: items } };
