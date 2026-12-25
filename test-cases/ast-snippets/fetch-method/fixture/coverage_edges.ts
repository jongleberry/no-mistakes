declare const restArgs: [string, RequestInit];
declare const restUrl: [string];
declare const flag: boolean;
declare const id: string;
declare const obj: Record<string, unknown>;
declare const list: string[];
declare const opts: RequestInit;
declare const other: RequestInit;

function localFn() {}
class LocalCls {}
enum LocalEnum {
  A,
}
const exportedLater = { method: "POST" };
export { exportedLater };
export default function defaultFn() {
  return [localFn, LocalCls, LocalEnum];
}

export function exerciseCoverageEdges(...rest: RequestInit[]) {
  const staticTplReq = new Request(`/api/static-tpl`, { method: "put" });
  const tplReq = new Request(`/api/tpl-${id}`, { method: "post" });
  const originReq = new Request(new URL("/api/origin", location.origin), {
    method: "patch",
  });
  const winOriginReq = new Request(
    new URL(`/api/win-${id}`, window.location.origin),
    { method: "delete" },
  );
  const spreadReq = new Request(...restUrl);
  fetch(staticTplReq);
  fetch(tplReq);
  fetch(originReq);
  fetch(winOriginReq);
  fetch(spreadReq);
  fetch(new Request());
  fetch(new globalThis.Request("/api/global-req", { method: "post" }));
  fetch(new Request(...restUrl));
  fetch(...restArgs);
  fetch("/api/spread-or", { method: "POST", ...(opts || other) });
  fetch("/api/spread-coalesce", { method: "POST", ...(opts ?? other) });
  fetch("/api/void-method", { method: void 0 });
  fetch("/api/num-key", { [1]: "ignored", method: "patch" });
  fetch("/api/rest-param", rest[0]);
  fetch("/api/exported-later", exportedLater);
  fetch(
    flag
      ? new Request("/api/a", { method: "post" })
      : new Request("/api/b", { method: "POST" }),
  );
  fetch("/api/cond-opts-fn", flag ? { method: "post" } : { method: "POST" });
  const arrowBlock = () => {
    const M = "put";
    fetch("/api/arrow-block", { method: M });
  };
  arrowBlock();
  for (let i = 0; i < 1; i++) {
    const VERB = "get";
    fetch("/api/for-loop", { method: VERB });
  }
  for (const key in obj) {
    fetch("/api/for-in", { method: key });
  }
  for (const item of list) {
    fetch("/api/for-of", { method: item });
  }
  try {
    throw new Error("x");
  } catch (err) {
    fetch("/api/catch-err", { method: err as string });
  }
  switch (id) {
    case "a": {
      const SW = "delete";
      fetch("/api/switch-case", { method: SW });
      break;
    }
    default:
      break;
  }
  const InnerClass = class NamedInner {
    static {
      const STATIC_VERB = "patch";
      fetch("/api/static-block", { method: STATIC_VERB });
    }
  };
  return InnerClass;
}

export function exerciseShadowedUrl(URL: new (p: string, b: string) => string) {
  fetch(new Request(new URL("/api/shadowed-url", location.origin)));
}
