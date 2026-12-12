const clean = async (_id: string) => {};

export const registry = {
  cb: Promise.resolve(clean) ?? (async (_id: string) => {}),
};
