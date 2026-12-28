import { test } from "bun:test";
import { load } from "./barrel";
import { middle } from "./unrelated";
test("never", () => { middle(); });
void load;
