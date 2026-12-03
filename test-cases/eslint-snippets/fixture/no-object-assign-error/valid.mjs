function assignWithLocalObject(Object) {
  return Object.assign(new Error("failed"), { code: "INVALID" });
}
const plain = {};
Object.assign(plain, { code: "INVALID" });
let mutable = new Error("failed");
Object.assign(mutable, { code: "INVALID" });
const { error } = new Error("failed");
Object.assign(error, { code: "INVALID" });
Object.assign(new Error("failed"));
// no-mistakes-disable-next-line no-object-assign-error -- legacy adapter
Object.assign(new Error("legacy"), { code: "LEGACY" });
