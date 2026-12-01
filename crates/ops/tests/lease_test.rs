mod mock_dynamodb;

use mock_dynamodb::MockDynamoDbStore;
use std::io;
use talus_ops::lease::{Lease, LeaseStore, acquire, heartbeat};

fn acquired(store: &MockDynamoDbStore) -> Lease {
    acquire(store, "talus", "us-east-1", "server-a", 1_000).unwrap()
}

#[test]
fn a_new_lease_records_the_holder_and_expires_after_sixty_seconds() {
    let store = MockDynamoDbStore::default();
    let expected = Lease {
        world: "talus".into(),
        region: "us-east-1".into(),
        holder: "server-a".into(),
        expires_at: 1_060,
    };
    assert_eq!(acquired(&store), expected);
    assert_eq!(store.row("talus"), Some(expected));
}

#[test]
fn a_held_lease_is_refused_naming_the_holder() {
    let store = MockDynamoDbStore::default();
    let held = acquired(&store);
    for holder in ["server-b", "server-a"] {
        let error = acquire(&store, "talus", "us-east-1", holder, 1_059).unwrap_err();
        assert_eq!(
            error.to_string(),
            "world talus is leased to server-a until 1060"
        );
    }
    assert_eq!(store.row("talus"), Some(held));
}

#[test]
fn a_heartbeat_extends_the_lease_from_now() {
    let store = MockDynamoDbStore::default();
    let renewed = heartbeat(&store, &acquired(&store), 1_059).unwrap();
    assert_eq!(renewed.expires_at, 1_119);
    assert_eq!(store.row("talus"), Some(renewed));
}

#[test]
fn a_heartbeat_at_or_after_expiry_is_refused_and_writes_nothing() {
    let store = MockDynamoDbStore::default();
    let lease = acquired(&store);
    for now in [1_060, 9_000] {
        assert_eq!(
            heartbeat(&store, &lease, now).unwrap_err().to_string(),
            "lease for world talus is lost: stop writing"
        );
    }
    assert_eq!(store.row("talus"), Some(lease));
}

#[test]
fn a_heartbeat_with_an_outdated_lease_is_refused() {
    let store = MockDynamoDbStore::default();
    let outdated = acquired(&store);
    let current = heartbeat(&store, &outdated, 1_030).unwrap();
    assert!(heartbeat(&store, &outdated, 1_031).is_err());
    assert_eq!(store.row("talus"), Some(current));
}

#[test]
fn names_that_are_empty_too_long_or_unsafe_are_rejected() {
    let store = MockDynamoDbStore::default();
    let long = "a".repeat(129);
    for bad in ["", "a b", "a\nb", &long] {
        for [world, region, holder] in [[bad, "r", "h"], ["w", bad, "h"], ["w", "r", bad]] {
            let error = acquire(&store, world, region, holder, 1).unwrap_err();
            assert_eq!(error.kind(), io::ErrorKind::InvalidInput);
        }
    }
    assert_eq!(store.row("w"), None);
}

struct UnreachableStore;

impl LeaseStore for UnreachableStore {
    fn get(&self, _world: &str) -> io::Result<Option<Lease>> {
        Err(io::Error::other("store unreachable"))
    }

    fn put_if(&self, _lease: &Lease, _expected: Option<&Lease>) -> io::Result<bool> {
        Err(io::Error::other("store unreachable"))
    }
}

#[test]
fn an_unreachable_store_gives_no_lease_and_no_renewal() {
    assert!(acquire(&UnreachableStore, "talus", "us-east-1", "server-a", 1).is_err());
    let lease = acquired(&MockDynamoDbStore::default());
    assert!(heartbeat(&UnreachableStore, &lease, 1_001).is_err());
}
