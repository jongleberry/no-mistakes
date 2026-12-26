// Ignored, and on disk or declared.
import { generated } from "./generated.mts";
import type { Generated } from "./generated.mts";
import { fresh } from "./fresh.mts";
import { bundle } from "./built/bundle";
import type { Local } from "./nested/local";
import { types } from "@gen/types";
import { built } from "@fixture/pkg";
import("./generated.mjs");
require("./generated.mts");
new Worker(new URL("./fresh.worker.js", import.meta.url));

// Visible to Git.
import { kept } from "./kept";
import { tracked } from "./tracked";
import { shadow } from "./shadow";

// Still missing.
import { built as legacy } from "@fixture/main-only";
import { aliased } from "@fixture/aliased";
import { missing } from "./missing";
import { typo } from "./typo.js";
import { negated } from "./negated.mts";
import { declOnly } from "./decl-only.mjs";
import { folder } from "./built";
const name = "generated";
import(`./${name}.mts`);
new Worker(new URL("./missing.worker.js", import.meta.url));

// Not loaded, so only unknown.
new URL("./output.json", import.meta.url);

export const runtime = [generated, fresh, bundle, types, built, kept, tracked, shadow, legacy, aliased, missing, typo, negated, declOnly, folder];

