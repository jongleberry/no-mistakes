class Pricing {
    fun fee(size: Int, urgent: Boolean): Int {
        if (size > 0 && urgent) {
            return if (size > 10) 2 else 1
        }
        return 0
    }
}
