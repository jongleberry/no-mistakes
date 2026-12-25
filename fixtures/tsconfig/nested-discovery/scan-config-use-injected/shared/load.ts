export function loadShape(require: (path: string) => { sides: number }) {
  return require("@shape");
}
