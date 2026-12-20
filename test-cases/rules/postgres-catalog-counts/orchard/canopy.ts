export function canopy(opts: { bare: boolean }) {
  return opts.bare ? "TRUE" : "stock IS NOT NULL";
}
