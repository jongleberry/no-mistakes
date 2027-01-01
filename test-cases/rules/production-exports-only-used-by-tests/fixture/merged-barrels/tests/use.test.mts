import type { Choice } from "../src/status.mts";
import { Code, type Both, Query } from "../src/index.mts";
import type { Caption } from "../src/types.mts";
const label: Caption = "test";
const both: Both = true;
const query: typeof Query = 2;
console.log(label, Code, both, query);
const choice: Choice = "yes";
console.log(choice);
