export const loadUi = (name: string) => import(`@acme/ui/${name}`);
export const loadLocal = (name: string) => import(`#ui/${name}`);
