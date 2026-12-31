import { returnList } from "./uses";
const include = ["base.test.ts"];
const result = returnList(include);
result.push("added.test.ts");
export default { test: { include } };
