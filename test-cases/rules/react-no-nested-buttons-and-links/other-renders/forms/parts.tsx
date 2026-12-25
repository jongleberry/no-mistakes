export function Menu({ children }: { children: unknown }) {
  return <button type="button">{children}</button>;
}

export function Card({ children }: { children: unknown }) {
  return <button type="button">{children}</button>;
}

export function Ping({ children, deep }: { children: unknown; deep?: boolean }) {
  return deep ? <Pong>{children}</Pong> : <button type="button">{children}</button>;
}

export function Pong({ children }: { children: unknown }) {
  return <Ping>{children}</Ping>;
}
