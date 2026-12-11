import { write } from "@fixture/store";

type Callback = (id: string) => Promise<void>;
declare function loadOrNull(): Callback | Promise<Callback> | null;

export const registry = {
  cb: loadOrNull() ?? ((id: string) => write(id)),
};
