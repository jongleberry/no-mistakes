import { useReturned } from "./elements";
const items = [{ test: { include: ["base.test.ts"] } }];
const result = useReturned(items);
result.test.include.push("added.test.ts");
export default { test: { projects: items } };
