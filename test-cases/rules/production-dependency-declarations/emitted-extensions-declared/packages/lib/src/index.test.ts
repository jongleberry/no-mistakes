import { server } from "./testkit.js";
import { start } from "./index.js";

test("start", () => start(server));
