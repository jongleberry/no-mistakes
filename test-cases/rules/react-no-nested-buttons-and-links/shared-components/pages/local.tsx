import type { ReactNode } from "react";

function LocalButton({ children }: { children: ReactNode }) {
  return <button type="button">{children}</button>;
}

function Reassigned({ children }: { children: ReactNode }) {
  children = <a href="/items">Items</a>;
  return <button type="button">{children}</button>;
}

class Legacy {
  props!: { children: ReactNode };
  render() {
    return <button type="button">{this.props.children}</button>;
  }
}

export const Local = () => (
  <>
    <LocalButton>
      <a href="/items">same file</a>
    </LocalButton>
    <LocalButton>Save</LocalButton>
  </>
);

export { Reassigned, Legacy };
