import { loom } from "weaving";

const replacement = { loom: () => {} };
const mocks = { ...replacement };

export const explicit = { ...require("weaving"), loom: () => {} };
export const replaced = { loom, ...mocks };
