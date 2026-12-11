type Callback = (id: string) => Promise<void>;
declare function loadCallback(): Promise<Callback> | null;

const clean = async (_id: string) => {};

export const registry = {
  direct: async (_id: string) => {},
  mixed: loadCallback() ?? (async (_id: string) => {}),
  promised: new Promise<Callback>((resolve) => resolve(clean)),
  unconfiguredPromise: new Promise<Callback>((resolve) => resolve(clean)),
  conditionOnly: (async (_id: string) => {}) && loadCallback(),
  clean: async (_id: string) => {},
};
