const Q = { sel: "SELECT" };

export function broken() {
  return `${Q.sel} * FROM t WHERE`;
}
