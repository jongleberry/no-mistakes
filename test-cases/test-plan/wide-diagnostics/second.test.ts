void import("./a");
void import("./b");
import { readFileSync } from "node:fs";
readFileSync(process.env.INPUT);
void import(process.env.EXTRA_MODULE);
