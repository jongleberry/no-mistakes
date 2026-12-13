export function choose(flag) {
  if (flag === null) {
    return class {
      skip() {}
    };
  }
  if (flag) {
    return class {
      read() {
        const result = 1;
        return result;
      }
    };
  }
  return class {
    read() {
      return 1;
    }
  };
}
