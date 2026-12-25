// The alias has another name than its folder.
export const loadDesign = (name: string) => import(`@ds/${name}`);
// Control: the literal load through such an alias.
export const loadLink = () => import("@links/link-button");
// Control: the alias has the name of its folder.
export const loadWidget = (name: string) => import(`@widgets/${name}`);
// Control: an external npm package template load.
export const loadExternal = (name: string) => import(`ext-ui/${name}`);
