//! Mock of the AWS DynamoDB lease table: in memory, with the same all-or-nothing conditional write.

use std::collections::HashMap;
use std::io;
use std::sync::{Barrier, Mutex};
use talus_ops::lease::{Lease, LeaseStore};

#[derive(Default)]
pub struct MockDynamoDbStore {
    rows: Mutex<HashMap<String, Lease>>,
    /** When set, every read waits for the other client, so both decide on the same old row. */
    read_together: Option<Barrier>,
}

impl MockDynamoDbStore {
    pub fn reading_together(clients: usize) -> Self {
        Self {
            read_together: Some(Barrier::new(clients)),
            ..Self::default()
        }
    }

    pub fn row(&self, world: &str) -> Option<Lease> {
        self.rows.lock().unwrap().get(world).cloned()
    }
}

impl LeaseStore for MockDynamoDbStore {
    fn get(&self, world: &str) -> io::Result<Option<Lease>> {
        let row = self.rows.lock().unwrap().get(world).cloned();
        if let Some(barrier) = &self.read_together {
            barrier.wait();
        }
        Ok(row)
    }

    fn put_if(&self, lease: &Lease, expected: Option<&Lease>) -> io::Result<bool> {
        let mut rows = self.rows.lock().unwrap();
        if rows.get(&lease.world) != expected {
            return Ok(false);
        }
        rows.insert(lease.world.clone(), lease.clone());
        Ok(true)
    }
}
