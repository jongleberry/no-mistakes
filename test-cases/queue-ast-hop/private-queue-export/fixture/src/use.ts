import * as queues from "./parcels";
import { parcels as importedNamed } from "./imported";
import * as importedNs from "./imported";

export const save = () => queues.parcels.add("row", {});
export const saveImportedNamed = () => importedNamed.add("row", {});
export const saveImportedNs = () => importedNs.parcels.add("row", {});
