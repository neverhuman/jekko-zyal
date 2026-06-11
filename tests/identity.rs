use jekko_zyal::{identity, validate_identity};

#[test]
fn public_identity_contract_is_stable() {
    validate_identity().expect("identity validates");
    let (repo, role, profile) = identity();
    assert_eq!(repo, "jekko-zyal");
    assert_eq!(role, "domain");
    assert_eq!(profile, "rust-domain");
}
