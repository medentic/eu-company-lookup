//! Bounded local-only evidence, explicitly selected outside ordinary tests.
crate::test_support::retained_registry::define_simple_probe! {
    country = "FR",
    env = "FR_RUN_DIR",
    id = FrBusinessId,
    client = FrRegistryClient,
    facade = with_test_french
}
