export const ARCHIVED = "archived";
export const MORE = ["archived"] as const;
export const DEFAULTS = { slug: "archived" };
export type Extra = "archived";
export const defineRoutes = <T,>(routes: T) => routes;
