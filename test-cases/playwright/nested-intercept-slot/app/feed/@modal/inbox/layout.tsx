export default function InboxLayout({
  children,
  detail,
}: {
  children: React.ReactNode;
  detail: React.ReactNode;
}) {
  return <div>{children}{detail}</div>;
}
