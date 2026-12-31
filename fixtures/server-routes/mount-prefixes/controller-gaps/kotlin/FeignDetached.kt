val CLIENT_NAME = "visits"
@FeignClient("visits")
@RequestMapping(Paths.CLIENT)
interface DetachedVisitsClient {
  @RequestMapping(method = [RequestMethod.GET], path = ["/detached-visits"])
  fun listDetached(): Any
  @Deprecated("/$dynamic")
  fun dynamic(): Any
}
