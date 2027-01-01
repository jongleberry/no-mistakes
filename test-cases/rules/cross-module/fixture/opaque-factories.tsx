import { Button } from "./components";

declare const key: string;
declare const api: { options(): object };
declare const inputs: [{}];
function options(extra = {}) {
  return { ...extra };
}
function nested(extra = {}) {
  return { ...options(extra) };
}
function indirect(extra = {}) {
  return { value: arguments[0], ...extra };
}
function getter() {
  return { get label() { return key; } };
}
function changed() {
  return {};
}
changed = () => ({ "data-testid": "x" });
function unpack({ value } = { value: {} }) {
  return { ...value };
}
function read(extra = {}) {
  return { value: extra };
}
function pair(a: string, b: string) {
  return { a, b };
}

export const Examples = () => <>
  <Button {...api.options()} />
  <Button {...changed()} />
  <Button {...options(...inputs)} />
  <Button {...options({ [key]: true })} />
  <Button {...options({ __proto__: null })} />
  <Button {...options({ ...inputs[0] })} />
  <Button {...nested()} />
  <Button {...indirect()} />
  <Button {...getter()} />
  <Button {...unpack()} />
  <Button {...read()} />
  <Button {...pair("x", "y")} />
</>;
