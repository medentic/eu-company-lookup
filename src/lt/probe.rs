//! Bounded local-only evidence, explicitly selected outside ordinary tests.
crate::test_support::retained_registry::define_simple_probe! {
    country = "LT",
    env = "LT_RUN_DIR",
    id = LtBusinessId,
    client = LtRegistryClient,
    facade = with_test_lithuanian
}
