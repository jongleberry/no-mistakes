import { Button, DropsProps } from "./components";

type Props = Record<string, unknown>;

declare const condition: boolean;
declare function loadProps(): Props;

const legacy = { "data-testid": "save" };
const changed: Props = {};
changed["data-testid"] = "save";

function Chooses(props: Props) {
  return condition ? <>{<><button {...props} /></>}</> : null;
}

const Overrides = function (props: Props) {
  return <button {...{ ...props, "data-testid": "static" }} />;
};

const NoParameter = () => <button />;
const DropsChildren = (props: Props) => <DropsProps><button {...props} /></DropsProps>;
const Unsupported = (props: Props) => loadProps();
const Recursive = (props: Props) => <Recursive {...props} />;
const DirectOverride = (props: Props) => <button {...props} data-testid="static" />;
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
  <Button {...changed} />
  <Button {...{ ...legacy, ...loadProps() }} />
  <Button {...(legacy as Props)} />
</>;
