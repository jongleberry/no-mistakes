type Props = Record<string, unknown>;

export function ForwardingButton(props: Props) {
  return <button {...props} />;
}

export function NonForwardingButton(_props: Props) {
  return <button />;
}
