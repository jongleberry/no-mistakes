import { loom as spin } from "weaving";
const disabled = false;
const enabled = true;
let mutable = false;
const opaque = mutable;

switch ((disabled ? spin : local)()) {
  default: break;
}
switch ((enabled ? spin : local)()) {
  default: break;
}
switch ((opaque ? spin : local)()) {
  default: break;
}
switch ((missing ? spin : local)()) {
  default: break;
}
function parameterDefault(value = (enabled ? spin : local)()) {
  const enabled = false;
}
parameterDefault();
function parameterDefaultDisabled(value = (disabled ? spin : local)()) {
  const disabled = true;
}
parameterDefaultDisabled();
