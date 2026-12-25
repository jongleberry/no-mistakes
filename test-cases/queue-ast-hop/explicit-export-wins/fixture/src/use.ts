import * as beside from "./beside";
import * as shop from "./shop";

export const save = () => shop.parcels.add("row", {});
export const saveBeside = () => beside.parcels.add("row", {});
