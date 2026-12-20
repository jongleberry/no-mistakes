import * as runtime from "weaving";
import { loom } from "weaving";
const kit = { ...runtime, loom: () => {} };
kit.loom();
const restored = { loom: () => {}, ...runtime };
restored.loom();
export const hidden = { ...{ loom }, loom: () => {} };
export const visible = { loom: () => {}, ...{ loom } };
export const partial = { ...{ loom, other: loom }, loom: () => {} };
