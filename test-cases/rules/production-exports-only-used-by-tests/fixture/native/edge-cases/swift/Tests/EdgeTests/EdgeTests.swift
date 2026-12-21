import CoreMain

func checkAll() {
    let _: (any SubProto)? = nil
    _ = PackageTestOnly()
    _ = TopAlias()
    _ = CoreMain.useSub()
}
