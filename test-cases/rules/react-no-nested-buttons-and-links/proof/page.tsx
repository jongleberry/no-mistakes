import Caption, { Glyph as Drawing, Toggle, Changed } from "./parts";
import Missing from "./missing";
const Copy = Drawing;
const value = 4;
const word = "items";
const alias = word;
const Mixed = () => active ? <Copy /> : <Toggle />;
const Mystery = () => <div>{unknown}</div>;
const Loop = () => <Loop />;
const Discard = ({ children }) => <strong>fixed</strong>;
const Opaque = ({ children }) => decorate(children);
const WithDefault = ({ children = <button /> }) => <div>{children}</div>;
const Optional = () => <span>{data?.name}</span>;
function Guard() {
  if (hidden) return null;
  return <label><a href="/">Show</a></label>;
}
export const safe = (
  <button>
    <h2><time>{active && alias}</time></h2>
    <Caption><Copy />{active ? value : "empty"}</Caption>
    <Discard><button /></Discard>
    <details />
    <select />
    <textarea />
    <audio controls />
    <video controls={true} />
    <span tabIndex={-1} />
    <p role="button" />
    <em contentEditable />
    <span role={role} />
    <audio controls={enabled} />
    <div tabIndex={index} />
    <div contentEditable={enabled} />
    <audio controls={false} />
    <video />
    <div contentEditable="false" role="img" />
    {[1, 2].map(n => <span>{n}</span>)}
    {["x"].map(() => { return <Drawing />; })}
    {1 + value}
  </button>
);
export const unsafe = (
  <button>
    <Caption children={<Toggle />} />
    <Mixed />
    <Guard />
    <WithDefault />
    {[1].map(() => <a href="/">Home</a>)}
    <div {...props}><button /></div>
  </button>
);
export const uncertain = (
  <button>
    <Changed />
    <Mystery />
    <Missing />
    <Opaque />
    <Optional />
    <Loop />
    <custom-element />
    <svg {...props} />
    {values.map(() => <span />)}
    {values?.map(() => <button />)}
    {[1].map?.(() => <span />)}
    {[1].map(() => unknown)}
    {active ? "open" : unknown}
    {unknown ?? "fallback"}
  </button>
);
export function shadow(Copy, word, undefined) {
  let count = 1;
  count = unknown;
  return <button>
    <Copy />
    {word}
    {count}
    {undefined}
  </button>;
}

const Action = ({ children }) => <button><Caption>{children}</Caption></button>;
const Via = () => <article><p>{ok && <button />}</p></article>;
const Branch = () => <div>{ok ? unknown : <Toggle />}</div>;
const memo = (fn) => unknown;
const Factory = memo(Drawing);
const Replaced = ({ children }) => {
  children = another;
  return <span>{children}</span>;
};
export const deeper = (
  <>
    <Action><a href="/">Open</a></Action>
    <Action><Via /></Action>
    <button><Branch /></button>
    <button><Factory /></button>
    <button><Replaced>text</Replaced></button>
    <button><span role={"link"} /></button>
    <button><input type="hidden" /></button>
    <button><summary /></button>
    <button><embed /></button>
    <button><iframe /></button>
    <button><area href="/go" /></button>
    <button><img useMap="#regions" /></button>
    <button><object useMap="#regions" /></button>
    <button><input type={mode} /></button>
    <button><img useMap={mapName} /></button>
    <button><img tabIndex={0} /></button>
    <button><p role={null} /></button>
    <button><Caption children=<em>Safe</em> /></button>
    <button><Caption children=<><button /></> /></button>
    <button><Caption {...props} /></button>
    <button>{[1].map(async () => <span />)}</button>
    <button>{[1].map(renderUnknown)}</button>
    <button>{[1].map(x => { x = other; return x; })}</button>
    <button>{[1].map(x => { if (x) return <button />; return null; })}</button>
    <button>{[1].map(x => { if (x) { return unknown; } })}</button>
    <button>{[1].map(x => { while (x) return other; })}</button>
    <button>{[1].map(x => { const a = 1; return a; })}</button>
  </>
);
const numbers = [1, 2];
const text = active ? "yes" : 0;
const mutable = [1, 2];
mutate(mutable);
export const lists = <button>
  {numbers.map(number => <mark>{number}</mark>)}
  {text}
  {mutable.map(number => <span>{number}</span>)}
  {[maybe].map(item => item)}
  {[1].map(({ field }) => field)}
  {[1].map(item => { return <>{item}<Toggle /></>; })}
  {[1].map(item => <span>{unknown ?? item}</span>)}
</button>;
export const defaults = <button>
  <WithDefault children=<span /> />
  <WithDefault children={unknown} />
  <WithDefault>{maybe}</WithDefault>
  {[undefined].map((item = <button />) => item)}
</button>;

export function Typed({ title: label, count, child }: {
  title: string; count: string | number; child: string | object;
}) {
  const icon = <Drawing />;
  const unsafe = <><Toggle /></>;
  return <button>
    {label}
    {count}
    {icon}
    {unsafe}
    {child}
    {unknown as string}
  </button>;
}
export const Single = (n: number) => <button>{n}</button>;
export const Field = (p: { name: string }) => <button>{p.name}</button>;
export const Nested = ({ info }: { info: { size: number } }) => <button>{info.size}</button>;
export function ChangedText(name: string) {
  name = unknown;
  return <button>{name}</button>;
}
export function ChangedField(p: { name: string }) {
  p.name = unknown;
  return <button>{p.name}</button>;
}
export const DefaultValue = (n: number = unknown) => <button>{n}</button>;
export const Computed = ({ [key]: value }: { key: string }) => <button>{value}</button>;
export function Through({children}:{children:string}) {
  return <button>{children}</button>;
}
export const misuse = <Through><a href="/">Open</a></Through>;

export function Stored({children}) {
  const content = <Caption>{children}</Caption>;
  return <button>{content}</button>;
}
export const stored = <Stored><Toggle /></Stored>;
import {TypeOnly} from "./parts";
export const erased = <button><TypeOnly /></button>;
