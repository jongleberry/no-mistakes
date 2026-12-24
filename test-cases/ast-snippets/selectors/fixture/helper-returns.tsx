// Every way through these ends in a string that can be read, or in no string.
const nullOr = (on: boolean) => (on ? "null-or" : null);
const noParams = () => window.name || "no-params";
function ifElse(on: boolean) {
  if (on) {
    return "if-else-a";
  } else {
    return "if-else-b";
  }
}
function switched(kind: string) {
  switch (kind) {
    case "a":
    case "b":
      return "switch-a";
    default:
      return "switch-b";
  }
}
function throwing(on: boolean) {
  if (on) return "throws";
  throw new Error();
}
function tried(on: boolean) {
  try {
    return "tried";
  } catch {
    return "caught";
  }
}
function finished(on: boolean) {
  try {
    void on;
  } finally {
    return "finally";
  }
}
function blocked(on: boolean) {
  {
    return "block";
  }
}

// Each of these can end somewhere unreadable.
function noDefault(kind: string) {
  switch (kind) {
    case "a":
      return "no-default";
  }
}
function broken(kind: string) {
  switch (kind) {
    default:
      if (kind) break;
      return "broken";
  }
}
function looped(items: string[]) {
  for (const item of items) return "looped";
}
function uncaught(on: boolean) {
  try {
    return "uncaught";
  } catch {}
}
const viaMember = (ids: { a: string }) => (ids.a ? "via-member" : ids.a);
const viaMissing = (on: boolean) => (on ? "via-missing" : window.ids.make());
const viaLocal = (name: string) => {
  const built = name ? `${name}-x` : "via-local";
  return built;
};
const viaRest = (...names: string[]) => names[0] ?? "via-rest";
const viaHelper = (name: string) => viaLocal(name) || "via-helper";

export function Helpers({ on, items }) {
  return (
    <form
      data-read={nullOr(on)}
      data-read={noParams()}
      data-read={ifElse(on)}
      data-read={switched("a")}
      data-read={throwing(on)}
      data-read={tried(on)}
      data-read={finished(on)}
      data-read={blocked(on)}
      data-unread={noDefault("a")}
      data-unread={broken("a")}
      data-unread={looped(items)}
      data-unread={uncaught(on)}
      data-unread={viaMember({ a: "" })}
      data-unread={viaMissing(on)}
      data-unread={viaLocal("a")}
      data-unread={viaRest("a")}
      data-unread={viaHelper("a")}
    />
  );
}
