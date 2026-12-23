//! `web/src/wire/generated/viewtree.ts` declares what it must hold.

#![cfg(feature = "host")]

#[test]
fn generates_the_hosts_contract_types() {
    let out = viewtree::contract::typescript();
    assert!(out.contains("export type SubPatch<K, V>"), "{out}");
    assert!(out.contains("export const OP"), "{out}");
}
