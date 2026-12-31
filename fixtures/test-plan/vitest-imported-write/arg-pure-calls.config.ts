import path from "node:path";
import { inspectPure } from "./helper";
const include = ["base.test.ts"];
const dir = "tests";
const _result = inspectPure(include, path.resolve(__dirname, dir), process.cwd());
export default { test: { include } };
