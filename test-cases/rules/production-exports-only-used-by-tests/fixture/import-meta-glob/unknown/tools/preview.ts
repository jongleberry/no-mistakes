// Quiet: an unread glob in src is no sign that production loads this file.
const name = String(process.env.PAGE);

export const page = import(name);
export const drafts = import.meta.glob("@pages/*.ts");
