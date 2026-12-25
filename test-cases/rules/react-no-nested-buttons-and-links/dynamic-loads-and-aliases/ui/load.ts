export const loadTs = (kind: string) => import(`./ts-loaded/${kind}`);
export const loadJson = (locale: string) => import(`./untouched/${locale}.json`);
export const loadExternal = (name: string) => import(`ext-i18n/${name}`);
