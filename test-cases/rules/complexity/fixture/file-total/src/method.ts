export default {
  "<file>"(x: number) {
    if (x === 0) return "none";
    if (x === 1) return "one";
    if (x === 2) return "two";
    if (x === 3) return "three";
    return "many";
  },
};
