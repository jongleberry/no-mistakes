export function Plain(key) {
  class Local {}
  new Local().toString();
  return new Date()[key]();
}
