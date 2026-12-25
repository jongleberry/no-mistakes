import type { ComponentType } from "react";

export function withSession<P extends object>(View: ComponentType<P>) {
  return function WithSession(props: P) {
    return <View {...props} />;
  };
}

export const withTheme = (theme: string) => (View: ComponentType) => (props: object) => (
  <div data-theme={theme}>
    <View {...props} />
  </div>
);

export function describeView(view: unknown) {
  return { view };
}
