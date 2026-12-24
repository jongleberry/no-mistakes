import type { ReactNode } from 'react';
import { theme } from '../lib/theme';

export default function Layout({ children }: { children: ReactNode }) {
  return (
    <html lang="en" data-accent={theme.accent}>
      <body>{children}</body>
    </html>
  );
}
