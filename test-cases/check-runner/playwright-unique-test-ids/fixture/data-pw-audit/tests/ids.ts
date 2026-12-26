export const importedId = 'pw-imported';
export const maybeId = process.env.LARCH_ID || 'pw-direct';
export const mutable = { open: 'pw-imported' };
const fixed = { open: 'pw-direct' };
export { fixed };
export default fixed;
export const renamed = { open: 'pw-imported' };
const alias = renamed;
alias.open = 'pw-direct';
