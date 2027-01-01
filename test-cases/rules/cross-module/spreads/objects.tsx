import { useCaption as caption, useOldCaption } from "./helpers";
import { useExternal } from "outside";
import { missing } from "./missing";
declare const flag: boolean;
declare const runtime: object;
const Tile = (props: object) => <div {...props} />;

const fixed = { title: "ok" };
const label = fixed.title;
const marked = { "data-testid": "bad", label };
const extra = { ...marked.label };
const attrs = caption();
const old = useOldCaption();
const external = useExternal();
const absent = missing();
const either = flag ? { title: "ok" } : {};
const conditional = flag ? { "data-testid": "maybe" } : {};
const opaque = flag && runtime;
const changed = { title: "ok" };
changed["data-testid"] = "bad";
const escaped = { title: "ok" };
const alias = escaped;
alias["data-testid"] = "bad";

function useLocal() {
  const title = "label";
  return { title };
}
const local = useLocal();
const renamed = local;
const optional = useLocal?.();
function unstable() { return {}; }
unstable = useLocal;
const reassigned = unstable();

export function render(useLocal: () => object) {
  const shadowed = useLocal();
  return <>
    <Tile {...fixed} />
    <Tile {...marked} />
    <Tile {...attrs} />
    <Tile {...old} />
    <Tile {...external} />
    <Tile {...absent} />
    <Tile {...either} />
    <Tile {...conditional} />
    <Tile {...opaque} />
    <Tile {...changed} />
    <Tile {...escaped} />
    <Tile {...local} />
    <Tile {...renamed} />
    <Tile {...optional} />
    <Tile {...reassigned} />
    <Tile {...shadowed} />
    <Tile {...{ ...caption(), role: "note" }} />
  </>;
}

const useTitle = () => {
  const title = "section";
  return { title };
};
const section = useTitle();
const hidden = section.title ? false : true;
export const header = <Tile {...section} hidden={hidden} />;
