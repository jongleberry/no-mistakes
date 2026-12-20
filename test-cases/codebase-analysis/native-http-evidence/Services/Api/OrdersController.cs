using Microsoft.AspNetCore.Mvc;

[ApiController]
[Route("legacy")]
[Route("api/v1")]
public class OrdersController : ControllerBase
{
    [HttpGet("orders")]
    public string List() => "ok";

    [HttpDelete]
    public string Delete() => "ok";
}

[Route("api")]
public class ItemsController : ControllerBase
{
    [Route("items"), HttpGet]
    public string Items() => "ok";

    [HttpPost("~/absolute")]
    public string Submit() => "ok";
}
