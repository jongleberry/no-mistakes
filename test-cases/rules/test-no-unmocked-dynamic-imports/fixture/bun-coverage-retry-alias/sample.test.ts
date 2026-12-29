import { test } from "bun:test";
import { importedOptions } from "./options";
const options = importedOptions;
function run() {}
test("alias", run, options);
test("direct", run, importedOptions);
test("within limit", run, { retry: 0 });
