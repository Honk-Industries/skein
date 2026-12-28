use super::route_name;

#[test]
fn suggested_name_for_a_second_route_is_valid() {
    assert_eq!(
        route_name("acme/swift-2.5", "acme/flex", None),
        "swift-2-5-acme-flex"
    );
    for tier in [None, Some("priority")] {
        let name = route_name(
            "acme/a-very-long.name-of-a-model-with-a-date-2026",
            "Some/Provider.eu",
            tier,
        );
        assert!(
            name.len() <= 40 && !name.contains(['.', '/']) && !name.ends_with('-'),
            "{name}"
        );
        assert!(tier.is_none_or(|t| name.ends_with(t)), "{name}");
    }
}
