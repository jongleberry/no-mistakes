import { parcelQueue } from "./parcel-copy";

export const ship = (id: string) => parcelQueue.add("ship", { id });
