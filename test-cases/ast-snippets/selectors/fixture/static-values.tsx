const BASE = "base";
const ALIAS = BASE;
const CYCLE_A: string = CYCLE_B;
const CYCLE_B: string = CYCLE_A;
const NESTED = { key: "spread-before", ...{} };
const SPREAD_BEFORE = { ...window.defaults, key: "after-spread" };
const DYNAMIC_KEY = { key: "before-dynamic", [window.name]: "x" };
const ACCESSORS = {
  get key() {
    return "getter";
  },
  method() {
    return "method";
  },
};
const SHORT = "shorthand";
const BY_NAME = { [window.name]: "dyn", SHORT, numbers: 1, ["literal-key"]: "literal-key-value" };
const ARRAY = ["array-item"];
const DELETED = { key: "deleted" };
delete DELETED.key;
const COUNTED = { key: "counted" };
COUNTED.key++;
const ASSIGNED = { key: "object-assigned" };
Object.assign(ASSIGNED, window.extra);
const PATTERNED = { key: "patterned" };
[PATTERNED.key] = window.list;
const CAST_WRITE = { key: "cast-write" };
(CAST_WRITE as any).key = window.name;
const READ_ONLY = { key: "only-read" };
Object.assign({}, READ_ONLY);
let REBOUND = { key: "rebound-object" };
REBOUND = window.ids;

function recursive(n: number): string {
  return n ? recursive(n - 1) : "recursion-end";
}
function outer() {
  const inner = () => "nested-return";
  class Local {
    name() {
      return "class-return";
    }
  }
  return "outer-return";
}
async function later() {
  return "async-return";
}
function* many() {
  return "generator-return";
}
const expression = function () {
  return "function-expression";
};
let rebound = () => "rebound-helper";
rebound = window.helper;

export function Page({ show, ids, list }) {
  let empty = null;
  empty = "after-null";
  let chosen = undefined;
  chosen ??= "after-nullish";
  let counter = "counter";
  counter += "!";
  let swapped = "swapped";
  [swapped] = list;
  let looped = "looped";
  for (looped of list) void 0;
  let added = "added-first";
  added = "added-second";
  const { destructured } = ids;
  const named = ids.make("member-call-argument");
  const flag = "flag";
  return (
    <div
      data-alias={ALIAS}
      data-cycle={CYCLE_A}
      data-nested={NESTED.key}
      data-spread-before={SPREAD_BEFORE.key}
      data-dynamic-key={DYNAMIC_KEY.key}
      data-getter={ACCESSORS.key}
      data-method={ACCESSORS.method}
      data-shorthand={BY_NAME.SHORT}
      data-literal-key={BY_NAME["literal-key"]}
      data-optional={BY_NAME?.SHORT}
      data-optional-computed={BY_NAME?.[show]}
      data-optional-call={expression?.()}
      data-optional-other={ids!}
      data-array={ARRAY[0]}
      data-deleted={DELETED.key}
      data-counted={COUNTED.key}
      data-assigned={ASSIGNED.key}
      data-patterned={PATTERNED.key}
      data-cast-write={CAST_WRITE.key}
      data-read-only={READ_ONLY.key}
      data-rebound-object={REBOUND.key}
      data-prop-member={ids.save}
      data-prop-call={ids.make()}
      data-global={window.name}
      data-recursive={recursive(1)}
      data-outer={outer()}
      data-async={later()}
      data-generator={many()}
      data-rebound-helper={rebound()}
      data-null={empty}
      data-nullish={chosen}
      data-counter={counter}
      data-swapped={swapped}
      data-looped={looped}
      data-added={added}
      data-destructured={destructured}
      data-named={named}
      data-and={flag && "and-right"}
      data-or={show || BASE}
      data-wrapped={(BASE as string)!}
      data-satisfies={BASE satisfies string}
    />
  );
}
