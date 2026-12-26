import { createRequire } from "node:module";
import { widgetColumns } from "./columns.js";

const load = createRequire(import.meta.url);
load.resolve(target);
