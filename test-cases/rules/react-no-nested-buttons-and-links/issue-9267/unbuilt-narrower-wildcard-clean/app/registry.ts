export const loadGen = (name: string) => import(`#gen/${name}`);
export const loadUi = (name: string) => import(`@ui/${name}`);
