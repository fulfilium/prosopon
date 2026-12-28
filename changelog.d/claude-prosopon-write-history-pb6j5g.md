# Changelog

- `prosopon_store::proof::Proofs` holds its checks in an `Arc`, so a server can keep an `Office<_, Signed>` behind a lock.
