using Microsoft.AspNetCore.Mvc;

[ApiController]
[Route("api/v1")]
public class OrdersController : ControllerBase
{
    [HttpGet("orders")]
    public string List() => "ok";
}
