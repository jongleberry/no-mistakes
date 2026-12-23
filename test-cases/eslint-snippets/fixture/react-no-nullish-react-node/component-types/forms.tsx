import * as React from "react";
import Default, {
  forwardRef as withRef,
  memo,
  type FC as Component,
  type FunctionComponent,
  type PropsWithChildren as WithChildren,
  type ReactNode,
} from "react";
import type { CardProps } from "./card";

interface PanelProps {
  icon?: ReactNode;
  title?: string;
}
type Slots<T> = { icon?: T };

export const Renamed: Component<PanelProps> = ({ icon }) => icon ?? "x"; // report
export const Long: FunctionComponent<PanelProps> = ({ icon }) => icon ?? "x"; // report
export const Namespace: React.FC<PanelProps> = (props) => props.icon ?? "x"; // report
export const DefaultImport: Default.FC<PanelProps> = ({ icon }) => icon ?? "x"; // report
export const Inline: React.FC<{ icon: ReactNode }> = ({ icon }) => icon ?? "x"; // report
export const Expression: React.FC<PanelProps> = function Expression({ icon }) {
  return icon ?? "x"; // report
};
export const Later: React.FC<PanelProps> = (props) => {
  const { icon } = props;
  return icon ?? "x"; // report
};
export const Generic: React.FC<Slots<ReactNode>> = ({ icon }) => icon ?? "x"; // report

export const Memo = memo<PanelProps>(({ icon }) => icon ?? "x"); // report
export const NamespaceMemo = React.memo<PanelProps>(({ icon }) => icon ?? "x"); // report
export const Ref = withRef<HTMLElement, PanelProps>(({ icon }) => icon ?? "x"); // report
export const NamespaceRef = React.forwardRef<HTMLElement, PanelProps>(
  function Ref({ icon }) {
    return icon ?? "x"; // report
  },
);
export const Both = memo(
  withRef<HTMLElement, PanelProps>((props) => props.icon ?? "x"), // report
);

export function Partially({ icon }: Partial<PanelProps>) {
  return icon ?? "x"; // report
}
export function Fully(props: Required<PanelProps>) {
  return props.icon ?? "x"; // report
}
export function Combined({ icon, children }: WithChildren<PanelProps>) {
  return [icon ?? "x", children]; // report
}
export function Imported({ children }: WithChildren<CardProps>) {
  return children ?? "x"; // report
}
export function Unknown({ children }: WithChildren<unknown>) {
  return children ?? "x"; // report
}
export function Nested({ children }: Readonly<React.PropsWithChildren<PanelProps>>) {
  return children ?? "x"; // report
}

type Props = WithChildren<{ title?: string }>;
interface CardBody extends WithChildren<PanelProps> {
  footer?: string;
}
interface CardShell extends React.PropsWithChildren {
  footer?: string;
}
interface CardCopy extends Readonly<PanelProps> {
  footer?: string;
}
export const Alias: Component<Props> = ({ children }) => children ?? "x"; // report
export const Body = ({ children }: CardBody) => children ?? "x"; // report
export const Shell = ({ children }: CardShell) => children ?? "x"; // report
export const Copy = ({ icon }: CardCopy) => icon ?? "x"; // report
