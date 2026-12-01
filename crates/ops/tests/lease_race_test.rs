mod mock_dynamodb;

use mock_dynamodb::MockDynamoDbStore;
use std::sync::Barrier;
use std::thread;
use talus_ops::lease::{Lease, LeaseStore, acquire};

fn assert_one_winner(store: &MockDynamoDbStore) {
    let results = thread::scope(|scope| {
        ["server-a", "server-b"]
            .map(|holder| scope.spawn(move || acquire(store, "talus", "us-east-1", holder, 1_000)))
            .map(|client| client.join().unwrap())
    });

    let (winners, losers): (Vec<_>, Vec<_>) = results.into_iter().partition(Result::is_ok);
    assert_eq!((winners.len(), losers.len()), (1, 1));
    assert_eq!(
        losers[0].as_ref().unwrap_err().to_string(),
        "lease for world talus was taken by another server"
    );
    let winner = winners[0].as_ref().unwrap();
    assert_eq!(store.row("talus").as_ref(), Some(winner));
}

#[test]
fn two_clients_starting_at_once_get_exactly_one_lease() {
    for _ in 0..100 {
        let mut store = MockDynamoDbStore::default();
        store.read_together = Some(Barrier::new(2));

        assert_one_winner(&store);
    }
}

#[test]
fn two_clients_taking_a_stale_lease_at_once_get_exactly_one_lease() {
    for _ in 0..100 {
        let mut store = MockDynamoDbStore::default();
        let stale = Lease {
            world: "talus".into(),
            region: "us-east-1".into(),
            holder: "crashed".into(),
            expires_at: 900,
        };
        assert!(store.put_if(&stale, None).unwrap());
        store.read_together = Some(Barrier::new(2));

        assert_one_winner(&store);
    }
}
