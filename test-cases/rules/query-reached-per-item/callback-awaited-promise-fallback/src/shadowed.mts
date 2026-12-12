type Callback = (id: string) => Promise<void>;
declare const Promise: { resolve(value: Callback): Callback | null };
const clean = async (_id: string) => {};

export const registry = {
  cb: Promise.resolve(clean) ?? (async (_id: string) => {}),
};
