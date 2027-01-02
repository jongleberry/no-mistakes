import { external } from "outside";
const Box = (props: object) => <div {...props} />;
type Props = { title?: string };

function Plain(props: Props) {
  const title = props.title;
  return <Box {...props} title={title} />;
}
function Known({ title, ...rest }: Props) {
  const label = title;
  return <Box {...rest} title={label} />;
}
function Bad({ title, ...rest }: Props) {
  const label = title;
  return <Box {...rest} title={label} />;
}
function Unsafe(props: Props) {
  const label = "external";
  return <Box {...props} title={label} />;
}
function Escapes(props: Props) {
  const label = "alias";
  return <Box {...props} title={label} />;
}
const Alias = Escapes;
const clean = { title: "value" };
export const demo = <>
  <Plain title="value" />
  <Known {...clean} />
  <Known />
  <Bad data-testid="bad" />
  <Bad {...{ "data-testid": "bad" }} />
  <Unsafe {...external} />
  <Escapes />
  <Alias {...external} />
</>;

type Restricted = { title: string; "data-testid"?: never };
export function RestrictedView({ title, ...rest }: Restricted) {
  const label = title;
  return <Box {...rest} title={label} />;
}
export function Open({ title, ...rest }: Props) {
  const label = title;
  return <Box {...rest} title={label} />;
}
export function Removed({ "data-testid": discarded, ...rest }: object) {
  const label = "stripped";
  return <Box {...rest} title={label} />;
}

function card(props: Props = {}) {
  const title = "detail";
  return <Box {...props} title={title} />;
}
card();
card({ title: "detail" });

function optionalCard(props: Props) {
  const title = "optional";
  return <Box {...props} title={title} />;
}
optionalCard?.({});

function passed(props: Props) {
  const title = "passed";
  return <Box {...props} title={title} />;
}
external(passed);

interface WithoutId { "data-testid"?: never }
export function Narrow({ title, ...rest }: Props & WithoutId) {
  const label = title;
  return <Box {...rest} title={label} />;
}

export const Wrapped = function Inner(props: Props) {
  const sibling = <Inner title="nested" />;
  return <Box {...props} />;
};
