type Props = Record<string, unknown>;

export function Button(props: Props) {
  return <button {...props} />;
}

export const Panel = (props: Props) => <section><Button {...props} /></section>;

export function DropsProps(_props: Props) {
  return <button />;
}

export function Filters({ "data-testid": _old, ...rest }: Props) {
  return <button {...rest} />;
}

export default (props: Props) => {
  return <><button {...{ ...props }} /></>;
};
