export const loadEsm = (name: string) => import(`@acme/both/${name}`);
export const loadCjs = (name: string) => require(`@acme/both/${name}`);
