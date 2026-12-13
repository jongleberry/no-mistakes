export function choose(left: boolean, right: boolean) {
  if (left /* flag */ && right) {
    return class {
      read() {
        return 1;
      }
    };
  }
}
