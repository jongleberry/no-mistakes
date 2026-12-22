using System.Net.Http;
class Client {
    void Run(HttpClient client, string url) {
        client.GetAsync(url);
    }
}
