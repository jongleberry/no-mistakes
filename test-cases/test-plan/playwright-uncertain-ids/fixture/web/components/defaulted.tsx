// Without an `id` in the options, the default keeps the first string.
export function Defaulted({ options }: { options: { id?: string } }) {
  let id = "defaulted-own";
  ({ id = id } = options);
  return <div data-testid={id} />;
}
