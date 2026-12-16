export function lengths() {
  const array = [() => 1];
  const callback = () => 2;
  const wrapped = { items: [() => 3] };
  return array.length + callback.length + wrapped.items.length;
}
