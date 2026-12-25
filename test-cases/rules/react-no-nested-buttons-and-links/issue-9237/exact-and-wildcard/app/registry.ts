export const loadUi = (name: string) => import(`@acme/ui/${name}`);
export const loadDs = (name: string) => import(`@ds/${name}`);
