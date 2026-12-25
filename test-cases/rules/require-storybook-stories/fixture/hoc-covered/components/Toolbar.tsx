function withBorder(View: () => JSX.Element) {
  const Bordered = () => <div className="border">{View()}</div>;
  Bordered.displayName = "Bordered";
  return Bordered;
}

export const Toolbar = withBorder(() => <nav />);
