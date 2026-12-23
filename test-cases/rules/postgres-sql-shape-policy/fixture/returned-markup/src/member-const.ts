const Q = { bad: "SELECT * FROM t WHERE" };

export function broken() {
  return Q.bad;
}
