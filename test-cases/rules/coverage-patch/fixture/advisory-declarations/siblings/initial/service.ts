export function choose(left: boolean, right: boolean) {
  if (left&&right) {
    return class {
      read() {
        return 1;
      }
    };
  }
}
