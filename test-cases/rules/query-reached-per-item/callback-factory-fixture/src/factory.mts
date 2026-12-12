import { write } from "./db.mjs";

export function makeCallback() {
  return (id: string) => write("UPDATE tasks SET seen = true WHERE id = $1", id);
}

export const exportedCallback = makeCallback();

declare function decorate(callback: ReturnType<typeof makeCallback>): ReturnType<typeof makeCallback>;
export const opaqueCallback = decorate(exportedCallback);
