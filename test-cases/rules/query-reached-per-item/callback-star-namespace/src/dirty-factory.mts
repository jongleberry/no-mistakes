import { write } from "@fixture/store";

export const dirty = (id: string) => write(id);
export const clean = (id: string) => write(id);
