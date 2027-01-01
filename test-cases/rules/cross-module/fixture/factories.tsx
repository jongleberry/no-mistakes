import { Button } from "./components";

function plain() {
  return { title: "open" };
}

function styled(extra = {}) {
  return { role: "tab", ...extra };
}

function opaque(extra = {}) {
  return { title: consume(extra), ...extra };
}

declare function consume(value: object): string;
declare const runtime: object;

export const Gallery = () => <>
  <Button {...plain()} />
  <Button {...styled()} />
  <Button {...styled({ "data-pw": "tab" })} />
  <Button {...styled({ "data-testid": "legacy" })} />
  <Button {...styled(runtime)} />
  <Button {...opaque({})} />
</>;
