import { load, save } from "./server/db";

export const copy = (id: string) => save(load(id));
