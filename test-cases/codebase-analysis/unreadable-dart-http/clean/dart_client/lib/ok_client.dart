import 'package:http/http.dart' as http;

Future<void> loadOrders() async {
  await http.get(Uri.parse("/api/orders"));
}
