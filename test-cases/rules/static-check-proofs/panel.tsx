function Panel(props: Record<string, unknown>) {
  return <section {...props} />;
}

function prepared(value: string) {
  const title = value.trim();
  return { title };
}

const arrow = (value: string) => ({ title: value });
function named(title: string) {
  return { title };
}

function stored() {
  const attrs: Record<string, unknown> = {};
  attrs["data-testid"] = "changed";
  return attrs;
}

function configurable(extra = {}) {
  return { title: "page", ...extra };
}

export function render(flag: boolean, key: string, unknown: object) {
  return <>
    <Panel {...prepared("A")} />
    <Panel {...arrow("B")} />
    <Panel {...named("C")} />
    <Panel {...configurable()} />
    <Panel {...configurable({ role: "region" })} />
    <Panel {...(flag && { title: "D" })} />
    <Panel {...(flag ? { id: "one" } : { title: "two" })} />
    <Panel {...(flag && { "data-testid": "maybe" })} />
    <Panel {...(flag ? { "data-testid": "yes" } : {})} />
    <Panel {...(flag ? { "data-testid": "a" } : { "data-testid": "b" })} />
    <Panel {...stored()} />
    <Panel {...configurable({ [key]: "computed" })} />
    <Panel {...configurable({ title: "page", ...unknown })} />
    <Panel {...configurable({ get title() { return "getter"; } })} />
  </>;
}

export function nested() {
  function named() {
    return {};
  }
  return <Panel {...named()} />;
}

let choose = () => ({});
choose = () => ({ "data-testid": "dynamic" });
export const changed = <Panel {...choose()} />;
export const literalKey = <Panel {...configurable({ ["data-testid"]: "known" })} />;
const block = () => {
  return { "data-testid": "fixed" };
};
export const fromBlock = <Panel {...block()} />;
