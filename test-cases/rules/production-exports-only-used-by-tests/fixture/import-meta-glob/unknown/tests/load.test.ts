// Quiet, like tools/preview.ts.
const name = String(process.env.PAGE);

export const page = import(name);
export const pages = import.meta.glob("@pages/*.ts");
