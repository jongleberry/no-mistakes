export default function UserPage() {
  void fetch("/api/users");
  return <a>User</a>;
}
