import { copy } from "./direct";

export const copyAll = (ids: string[]) => ids.map(copy);
