import * as Widgets from "./components";

type Props = Record<string, unknown>;

declare const condition: boolean;
declare const key: string;
declare function loadProps(): Props;

const legacy = { "data-testid": "save" };

const ComputedOverwrite = (props: Props) => condition
  ? <button {...{ ...props, [key]: "replacement" }} />
  : <button {...props} {...loadProps()} />;

const DynamicOmit = ({ [key]: _removed, ...rest }: Props) => <button {...rest} />;

const NestedFragment = (props: Props) => <section aria-label="actions">
  <><button {...props} /></>
</section>;

function Reassigned(props: Props) {
  return <button {...props} />;
}
Reassigned = Widgets.DropsProps;

function LocalAlias(props: Props) {
  const attrs = { ...props };
  return <button {...attrs} />;
}

function Layout(props: Props) {
  return <section>{props.footer}</section>;
}

const NestedAttribute = (props: Props) => <Layout footer={<button {...props} />} />;

const MixedRender = (props: Props) => <section>
  <button {...props} />
  <Layout footer={<button {...{ ...props }} />} />
</section>;

export const Boundaries = () => <>
  <ComputedOverwrite {...legacy} />
  <DynamicOmit {...legacy} />
  <NestedFragment {...legacy} />
  <Reassigned {...legacy} />
  <LocalAlias {...legacy} />
  <Widgets.Button.Nested {...legacy} />
  <NestedAttribute {...legacy} />
  <MixedRender {...legacy} />
</>;
