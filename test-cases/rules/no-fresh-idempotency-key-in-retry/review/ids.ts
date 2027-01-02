function fresh() {
  return "fixture";
}
export { fresh as nextId };
export const client = { issue: fresh };
