import { write } from "@fixture/store";

type Callback = (id: string) => Promise<void>;

declare function decorate(callback: Callback): Callback;
export const opaque = decorate((id) => write(id));
export const proven = (id: string) => write(id);
export const grouped = { run: (id: string) => write(id) };
