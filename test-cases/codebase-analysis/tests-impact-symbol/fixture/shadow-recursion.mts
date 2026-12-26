export const recur = function recur(n: number): number {
  return n ? recur(n - 1) : 0;
};

export function unrelated() {
  const local = function recur() {
    return recur();
  };
  return local;
}

export const shadow = function shadow(shadow: () => number) {
  return shadow();
};
