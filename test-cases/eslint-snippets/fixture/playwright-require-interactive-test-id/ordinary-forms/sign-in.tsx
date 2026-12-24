type Props = { token: string; kind: string; field: object };

export function SignIn({ token, kind, field }: Props) {
  return (
    <form method="post">
      <input type="hidden" name="csrf" value={token} />
      <input type={"hidden"} name="next" value="/orders" />
      <input {...field} type="hidden" />
      <input type="email" name="email" data-pw="email" />
      <input type="password" name="password" /> {/* report */}
      <input type={kind} name="other" /> {/* report */}
      <input type="hidden" {...field} /> {/* report */}
      <input name="plain" /> {/* report */}
      <button type="submit">Sign in</button> {/* report */}
    </form>
  );
}
