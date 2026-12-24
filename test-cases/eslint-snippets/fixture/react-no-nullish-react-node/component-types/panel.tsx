import { forwardRef, type FC, type PropsWithChildren, type ReactNode } from "react";

interface PanelProps {
  icon?: ReactNode;
}

export function Direct({ icon }: PanelProps) {
  return <p>{icon ?? <i />}</p>; // report
}

export const Annotated: FC<PanelProps> = ({ icon }) => <p>{icon ?? <i />}</p>; // report

export const Forwarded = forwardRef<HTMLParagraphElement, PanelProps>(({ icon }, ref) => {
  return <p ref={ref}>{icon ?? <i />}</p>; // report
});

export function Wrapped({ children }: PropsWithChildren) {
  return <p>{children ?? <i />}</p>; // report
}

export default function Layout({ children }: Readonly<{ children: ReactNode }>) {
  return <main>{children ?? <i />}</main>; // report
}
