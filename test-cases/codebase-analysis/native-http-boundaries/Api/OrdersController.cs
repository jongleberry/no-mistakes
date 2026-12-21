using Microsoft.AspNetCore.Mvc;

[ApiController]
[Route("api/orders")]
public class OrdersController : ControllerBase
{
    [HttpGet]
    public string List() => "ok";

    [HttpPost(Name = "create-order")]
    public string Create() => "created";
}
