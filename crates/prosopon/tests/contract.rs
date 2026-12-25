//! `web/src/wire/generated/prosopon.ts` declares what it must hold.

#[test]
fn generates_the_frameworks_contract_types() {
    let out = prosopon::contract::typescript();
    assert!(out.contains("export type Effect<A, X>"), "{out}");
    assert!(
        out.contains("export type Input<C, H, A, S = Never>"),
        "{out}"
    );
    assert!(
        out.contains("export type Waits<A, T> = A & { readonly waits?: (told: T) => void };"),
        "{out}"
    );
}
