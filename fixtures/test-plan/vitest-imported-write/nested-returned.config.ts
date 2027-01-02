import { useReturned } from "./elements";
const include = ["base.test.ts"];
const items = [include];
const result = useReturned(items);
result.push("added.test.ts");
export default { test: { include } };
