import { createRequire } from "node:module";
import { widgetColumns } from "./columns.js";

const load = createRequire(base);
load("./settings.json");
