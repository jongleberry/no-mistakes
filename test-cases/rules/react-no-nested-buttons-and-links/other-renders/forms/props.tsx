type Props = { children?: unknown; className?: string; count?: number; title?: string };

export function Destructured(props: Props) {
  const { children, ...rest } = props;
  return <button {...rest}>{children}</button>;
}

export function Renamed(props: Props) {
  const { children: label } = props;
  return <button type="button">{label}</button>;
}

export function Rest(props: Props) {
  const { className, ...others } = props;
  return <button className={className} {...others} />;
}

export function Titled(props: Props) {
  const { title } = props;
  return <button title={title}>{props.children}</button>;
}

export function Passed(props: Props) {
  register(props.children);
  return <button type="button">{props.children}</button>;
}

export function Copied(props: Props) {
  const copy = { ...props };
  register(copy);
  return <button type="button">{props.children}</button>;
}

export function Tested({ children, count }: Props) {
  if (typeof children === "string" && children != null) {
    log(-(count ?? 0));
  } else {
    log(count || 0);
  }
  return <button type="button">{!children ? "Save" : children}</button>;
}

export const Arrow = ({ children }: Props) => <button type="button">{children}</button>;
