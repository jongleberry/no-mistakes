export function label() {
  return "(SELECT d.label FROM depots d WHERE d.id = p.depot)";
}
