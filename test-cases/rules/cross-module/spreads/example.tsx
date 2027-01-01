const Button = (props: object) => <button {...props} />;

function useLabel() {
  const title = "open";
  return { title };
}

function Toolbar({ hidden, ...rest }: { hidden?: boolean }) {
  const label = useLabel();
  return <Button {...label} {...rest} />;
}

export const view = <Toolbar hidden />;
