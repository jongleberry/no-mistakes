import { Unavailable } from "./missing";
declare const flag: boolean;
declare const bag: object;
declare function change(input: object): void;
const Mark = (props: object) => <i {...props} />;
const fields = flag ? { title: "Short" } : null;
const other = flag ? { "data-testid": "old" } : null;
const always = flag ? { "data-testid": "old" } : { "data-testid": "new" };
const unsafe = flag ? { title: "Short" } : false;
const alias = unsafe;
change(alias);
let changed = { title: "Initial" };
changed = bag;
const Switch = (props: { info: object }) => <i {...props.info} />;
export const page = <>
  {fields ? <Mark {...fields} /> : null}
  {other ? <Mark {...other} /> : null}
  <Mark {...always} />
  <Mark {...unsafe} />
  <Mark {...changed} />
  <Mark {...(flag ? bag : null)} />
  <Mark {...(flag ? { title: "ok" } : false)} />
  <Mark {...fields} {...bag} />
  <Mark {...bag} {...{ "data-testid": "old" }} />
  <Unavailable {...bag} />
  <Switch {...bag} />
</>;
export function Shadow(fields: object) {
  return fields ? <Mark {...fields} /> : null;
}

const mixed = flag ? { title: "ok" } : { "data-testid": "legacy" };
const forwarded = flag ? mixed : bag;
const open = flag ? { title: "ok" } : null;
const escaped = flag ? open : null;
change(escaped);
const Unclear = (props: object) => <i {...transform(props)} />;
export const more = <>
  <Mark {...mixed} />
  <Mark {...forwarded} />
  <Mark {...open} />
  <Unclear {...bag} />
</>;

const Title = (props: { title: string }) => <i title={props.title} />;
export const namedRead = <Title {...bag} />;

const Badge = (props: object) => <Mark {...props} {...(flag ? { title: "Draft" } : null)} />;
export const explicit = <Badge data-testid="badge" />;
export const guarded = always ? <Mark {...always} /> : null;
