import 'package:http/http.dart' as http;

Future<void> loadOther() async {
  await http.get(Uri.parse("/api/orders"));
}
