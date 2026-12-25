import { parcels as namedParcels } from "./named-barrel";
import defaultFromParcels from "./default-from-barrel";
import importDefaultParcels from "./import-default-barrel";

export const shipNamed = () => namedParcels.add("ship", {});
export const shipDefaultFrom = () => defaultFromParcels.add("ship", {});
export const shipImportDefault = () => importDefaultParcels.add("ship", {});
