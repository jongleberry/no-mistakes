import 'package:http/http.dart' as http;

// Café users.
Future<void> loadUsers() async {
  await http.get(Uri.parse("/api/users"));
}
