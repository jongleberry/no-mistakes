export interface Props {
  title: string;
}
export const Root = ({ children }: { children?: unknown }) => <nav>{children}</nav>;
export const Item = () => <a>Item</a>;
export const Label = () => <b>Label</b>;
export const gap = 8;
