import { useMap } from "./elements";
const items = [{ test: { include: ["base.test.ts"] } }];
useMap(items);
export default { test: { projects: items } };
