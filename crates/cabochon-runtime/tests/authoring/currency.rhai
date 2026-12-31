fn read_amount(minor) { minor }
fn replace_amount(base, requested, minor) {
    if base != requested { throw "wrong base"; }
    minor
}
fn amount_trait() {
    #{ read: "amount.read", query: Fn("read_amount"),
       write: "amount.replace", edit: Fn("replace_amount") }
}
fn presentation_trait() {
    #{ views: [["sterling", "GBP", 1, 1], ["euro", "EUR", 6, 5]] }
}
#{ provider: "cabochon.currency", base: "GBP" }
    + amount_trait() + presentation_trait()
