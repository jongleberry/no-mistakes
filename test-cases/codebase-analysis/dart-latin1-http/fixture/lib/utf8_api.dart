import 'package:http/http.dart' as http;

// Cafe users.
Future<void> loadUsers() async {
  await http.get(Uri.parse("/api/users"));
}
