export function ActionButton({ children }: { children: React.ReactNode }) {
  return <button type="button">{children}</button>;
}

export function MaybeButton({
  active,
  children,
}: {
  active: boolean;
  children: React.ReactNode;
}) {
  return active ? <button type="button">{children}</button> : <div>{children}</div>;
}

export function WithDefaultInput({
  children = <input />,
}: {
  children?: React.ReactNode;
}) {
  return <div>{children}</div>;
}

export function LabelWithLink() {
  return (
    <label>
      <a href="/help">Help</a>
    </label>
  );
}

export const HiddenField = () => <input type="hidden" />;
export const RoleButton = () => <span role="button">Edit</span>;
export const RoleImage = () => <span role="img">Star</span>;
export const DynamicRole = ({ role }: { role: string }) => <span role={role}>Item</span>;
export const OverwrittenRole = (props: Record<string, unknown>) => (
  <span role="img" {...props}>Star</span>
);
