import { parcels as facadeParcels } from "./alias-beside-facade";
import { parcels as starParcels } from "./alias-beside-star";
import { parcels as namedParcels } from "./alias-exported";
import defaultParcels from "./alias-default";

export const shipFacade = () => facadeParcels.add("aliasFacade", {});
export const shipStar = () => starParcels.add("aliasStar", {});
export const shipNamed = () => namedParcels.add("aliasNamed", {});
export const shipDefault = () => defaultParcels.add("aliasDefault", {});
