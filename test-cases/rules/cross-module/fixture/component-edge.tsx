import { Button, DropsProps } from "./components";

type Props = Record<string, unknown>;

declare const condition: boolean;
declare function loadProps(): Props;

const legacy = { "data-testid": "save" };
const canonical = { "data-pw": "save" };
const changed: Props = {};
changed["data-testid"] = "save";

function Chooses(props: Props) {
  return condition ? <>{<><button {...props} /></>}</> : null;
}

const Overrides = function (props: Props) {
  return <button {...{ ...props, "data-testid": "static" }} />;
};

const NoParameter = () => <button />;
const NestedSpread = (props: Props) => <Button {...{ ...props }} />;
const AddsLegacy = (props: Props) => <Button {...{ ...props, "data-testid": "static" }} />;
const DropsChildren = (props: Props) => <DropsProps><button {...props} /></DropsProps>;
const Unsupported = (props: Props) => loadProps();
const Recursive = (props: Props) => <Recursive {...props} />;
const DirectOverride = (props: Props) => <button {...props} data-testid="static" />;
const NamespacedOnly = (_props: Props) => <svg xlink:href="#icon" />;
const Namespace = (props: Props) => <button {...props} ns:data-testid="qualified" />;

export default function (props: Props) {
  return <button {...props} />;
}

export const EdgeCases = () => <>
  <Chooses {...legacy} />
  <Overrides {...legacy} />
  <DirectOverride {...legacy} />
  <NoParameter {...legacy} />
  <DropsChildren {...legacy} />
  <Recursive {...legacy} />
  <Unsupported {...legacy} />
  <Namespace {...legacy} />
  <NamespacedOnly {...legacy} />
  <NestedSpread {...canonical} />
  <NestedSpread {...legacy} />
  <AddsLegacy {...canonical} />
  <Button {...changed} />
  <Button {...{ ...legacy, ...loadProps() }} />
  <Button {...(legacy as Props)} />
</>;
