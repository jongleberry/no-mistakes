using System.Net.Http;
class ClientCalls : BaseRoutes {
    async Task Load(string url) {
        await Pool.GetStringAsync(url);
        await Pool.GetFromJsonAsync<Item>(url);
    }
}
