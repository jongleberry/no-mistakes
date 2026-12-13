export function choose(flag) {
  if (flag) {
    return class {
      read() {
        return 1;
      }
    };
  }
  return class {
    read() {
      return 1;
    }
  };
}
