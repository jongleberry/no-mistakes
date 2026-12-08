import defaultApi from "./default_api.mjs";
import { repo as importedRepo } from "./sink.mjs";

export { starApi as renamedApi } from "./star_a.mjs";
export * from "./star_a.mjs";
export * from "./star_b.mjs";
export * as nsStar from "./star_a.mjs";
export { defaultApi as reexportedDefault, importedRepo };
