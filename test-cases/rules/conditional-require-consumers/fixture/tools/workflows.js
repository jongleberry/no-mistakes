import { readdirSync } from "node:fs";

export const workflows = readdirSync(".github/workflows");
