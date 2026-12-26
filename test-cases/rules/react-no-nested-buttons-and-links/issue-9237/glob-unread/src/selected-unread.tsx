export const loadBad = (pattern: string) => import.meta.glob(pattern);
export const loadUnknownAlias = import.meta.glob("@unknown/*.tsx");
export const loadAsset = import.meta.glob("**/*.svg");
