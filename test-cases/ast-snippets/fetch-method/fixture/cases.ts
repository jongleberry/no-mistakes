declare const opts: RequestInit;
declare const restArgs: [RequestInit];
declare const flag: boolean;
declare const dynKey: string;
declare const cfg: { method: string };
declare function buildOptions(): RequestInit;
declare function getVerb(): string;
declare function mutate(x: RequestInit): void;
declare const mutator: { fetch(x: RequestInit): void };

const VERB = "delete";
const CHAINED = VERB;
const METHOD_KEY = "method";
const LOCAL_OPTS = { method: "patch" };
const SAFE_HEADERS = { headers: { "x-trace": "1" } };
let mutableVerb = "POST";
var hoistedVerb = "POST";
export const EXPORTED_OPTS = { method: "POST" };
const mutatedOpts: RequestInit = { method: "POST" };
mutate(mutatedOpts);
const mutatedByMemberOpts: RequestInit = { method: "POST" };
mutator.fetch(mutatedByMemberOpts);

export function exerciseFetchMethods(
  paramOpts: RequestInit,
  paramMethod: string,
) {
  fetch("/api/absent");
  fetch("/api/empty-obj", {});
  fetch("/api/headers-only", { headers: { accept: "application/json" } });
  fetch("/api/undef-init", undefined);
  fetch("/api/null-init", null);
  fetch("/api/void-init", void 0);
  fetch("/api/method-undef", { method: undefined });

  fetch("/api/lit-post", { method: "POST" });
  fetch("/api/lit-lower", { method: "patch" });
  fetch("/api/lit-template", { method: `delete` });
  fetch("/api/lit-ts-wrap", { method: "put" as const } satisfies RequestInit);

  fetch("/api/const-verb", { method: VERB });
  fetch("/api/const-chained", { method: CHAINED });
  fetch("/api/const-key", { [METHOD_KEY]: "post" });
  fetch("/api/const-opts", LOCAL_OPTS);
  fetch("/api/spread-safe-const", { ...SAFE_HEADERS });

  fetch("/api/spread-before", { ...opts, method: "DELETE" });
  fetch("/api/spread-after", { method: "PUT", ...opts });
  fetch("/api/spread-only", { ...opts });
  fetch("/api/spread-arg", ...restArgs);
  fetch("/api/spread-and-headers", {
    method: "POST",
    ...(flag && { headers: { authorization: "token" } }),
  });
  fetch("/api/spread-and-cache", {
    headers: {},
    ...(flag && { cache: "no-store" }),
  });
  fetch("/api/spread-and-method", {
    method: "POST",
    ...(flag && { method: "PUT" }),
  });
  fetch("/api/spread-and-unknown", {
    method: "POST",
    ...(flag && opts),
  });

  fetch("/api/param-opts", paramOpts);
  fetch("/api/param-method", { method: paramMethod });

  fetch("/api/cond-disagree", { method: flag ? "POST" : "PUT" });
  fetch("/api/cond-agree", { method: flag ? "POST" : "post" });
  fetch("/api/cond-opts-disagree", flag ? { method: "POST" } : { method: "PUT" });
  fetch("/api/cond-opts-agree", flag ? { method: "POST" } : { method: "post" });

  fetch(new Request("/api/req-default"));
  fetch(new Request("/api/req-post", { method: "post" }));
  fetch(new Request("/api/req-unreadable", opts));
  fetch(new Request("/api/req-keep", { method: "POST" }), { headers: {} });
  fetch(new Request("/api/req-override", { method: "POST" }), { method: "put" });
  fetch(new Request("/api/req-override-unknown", { method: "POST" }), opts);
  const savedReq = new Request("/api/req-const", { method: "delete" });
  fetch(savedReq);
  const escapedReq = new Request("/api/req-escaped", { method: "DELETE" });
  escapedReq.headers.set("x-a", "1");
  fetch(escapedReq);
  fetch(escapedReq, { method: "PUT" });

  fetch("/api/call-opts", buildOptions());
  fetch("/api/call-method", { method: getVerb() });
  fetch("/api/member-method", { method: cfg.method });
  fetch("/api/dynamic-key", { [dynKey]: "POST" });
  fetch("/api/getter-method", {
    get method() {
      return "POST";
    },
  });
  fetch("/api/empty-method", { method: "" });

  fetch("/api/let-verb", { method: mutableVerb });
  fetch("/api/var-verb", { method: hoistedVerb });
  fetch("/api/exported-opts", EXPORTED_OPTS);
  fetch("/api/mutated-opts", mutatedOpts);
  fetch("/api/mutated-by-member-opts", mutatedByMemberOpts);
}

export function shadowedUndefined(undefined: RequestInit) {
  fetch("/api/shadow-undef", undefined);
}

export function shadowedRequest(Request: new (u: string, i?: RequestInit) => unknown) {
  fetch(new Request("/api/shadowed-req", { method: "POST" }) as unknown as string);
}

const NS_METHOD = "DELETE";
namespace api {
  const NS_METHOD = "POST";
  fetch("/api/ns-shadow", { method: NS_METHOD });
}
export function afterNamespace() {
  fetch("/api/ns-outer", { method: NS_METHOD });
}

declare function buildInput(): unknown;

export function exerciseRequestInputs(
  req: Request,
  reqInfo: RequestInfo,
  urlObj: URL,
  urlStr: string,
) {
  let letReq = new Request("/api/req-let", { method: "POST" });
  fetch(letReq);
  fetch(letReq, { method: "PUT" });
  var varReq = new Request("/api/req-var", { method: "POST" });
  fetch(varReq);
  const cloneSource = new Request("/api/req-clone-src", { method: "POST" });
  fetch(cloneSource.clone());
  fetch(cloneSource.clone(), { method: "PATCH" });
  fetch(req);
  fetch(req, { headers: {} });
  fetch(req, { method: "DELETE" });
  fetch(reqInfo);
  fetch(urlObj);
  fetch(urlStr);
  fetch(new URL("/api/url-obj", location.origin));
  fetch(buildInput() as Request);
  fetch(buildInput() as Request, { method: "PUT" });
}

export function shadowedTypeRequest() {
  type Request = string;
  const fn = (req: Request) => {
    fetch(req);
  };
  return fn;
}
