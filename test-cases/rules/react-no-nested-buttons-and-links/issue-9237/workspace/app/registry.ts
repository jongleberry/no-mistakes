// A template load of a workspace package.
export const loadUi = (name: string) => import(`@acme/ui/${name}`);
// A template load of a compiled workspace package whose dist/ exports are absent.
export const loadCompiled = (name: string) => import(`@acme/compiled/${name}`);
// Control: the literal load of a workspace package.
export const loadLink = () => import("@acme/links/link-button");
// Control: a relative template load.
export const loadForm = (name: string) => import(`../packages/forms/src/${name}`);
// Control: an external npm package template load.
export const loadExternal = (name: string) => import(`ext-ui/${name}`);
