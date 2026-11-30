mod mock_dynamodb;

use mock_dynamodb::MockDynamoDbStore;
use talus_ops::lease::{acquire, heartbeat};

#[test]
fn a_crashed_holders_lease_can_be_acquired_from_its_expiry_on() {
    let store = MockDynamoDbStore::default();
    acquire(&store, "talus", "us-east-1", "crashed", 1_000).unwrap();
    assert!(acquire(&store, "talus", "us-east-1", "server-b", 1_059).is_err());

    let taken = acquire(&store, "talus", "us-east-1", "server-b", 1_060).unwrap();

    assert_eq!(
        (taken.holder.as_str(), taken.expires_at),
        ("server-b", 1_120)
    );
    assert_eq!(store.row("talus"), Some(taken));
}

#[test]
fn a_holder_that_comes_back_cannot_renew_a_lease_that_was_taken() {
    let store = MockDynamoDbStore::default();
    let old = acquire(&store, "talus", "us-east-1", "crashed", 1_000).unwrap();
    let taken = acquire(&store, "talus", "us-east-1", "server-b", 1_060).unwrap();

    assert!(heartbeat(&store, &old, 1_059).is_err());
    assert_eq!(store.row("talus"), Some(taken));
}
