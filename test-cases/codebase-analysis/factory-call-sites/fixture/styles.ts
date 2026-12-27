function makeStyle() {
  return (size: number) => String(size);
}

const style = makeStyle();
export { style as button };
export const other = makeStyle();
export const small = style(1);
