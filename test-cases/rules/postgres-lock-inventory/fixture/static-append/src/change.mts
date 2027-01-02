import { changed as other } from "./parts.mjs";

const alias = other;
alias.append(" FOR UPDATE");

import * as shared from "./shared.mjs";
shared.exposed.append(" FOR UPDATE");
export * from "./forward.mjs";
const module = await import("./lazy.mjs");
module.lazy.append(" FOR UPDATE");
