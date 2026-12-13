//! Bounded local-only evidence, explicitly selected outside ordinary tests.
crate::test_support::retained_registry::define_simple_probe! {
    country = "IE",
    env = "IE_RUN_DIR",
    id = IeBusinessId,
    client = IeRegistryClient,
    facade = with_test_irish
}
