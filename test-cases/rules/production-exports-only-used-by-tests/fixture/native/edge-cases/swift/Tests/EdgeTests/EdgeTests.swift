import CoreMain

func checkAll() {
    let _: (any SubProto)? = nil
    _ = PackageTestOnly()
    _ = TopAlias()
    _ = CoreMain.useSub()
    let _: UserID = "id"
    _ = TestOnlyProdAlias()
}
