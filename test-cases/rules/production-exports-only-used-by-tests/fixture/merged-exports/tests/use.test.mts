import { defaulted } from "../src/default-source.mts";
import { shared } from "../src/shared-source.mts";
import type { Inline, Merged } from "../src/status.mts";

const statuses: [Inline, Merged] = ["open", "open"];
console.log(defaulted, shared, statuses);
