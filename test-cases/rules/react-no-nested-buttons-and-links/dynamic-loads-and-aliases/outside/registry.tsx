export const loadOutside = (kind: string) => import(`../ui/outside-loaded/${kind}`);
export const loadAlias = (kind: string) => import(`@/alias-loaded/${kind}`);
