use std::io;

const LEASE_SECONDS: u64 = 60;
const MAX_NAME_BYTES: usize = 128;

/** One `ops.leases` row; `expires_at` is in Unix seconds. */
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Lease {
    pub world: String,
    pub region: String,
    pub holder: String,
    pub expires_at: u64,
}

pub trait LeaseStore {
    /** Must be a strongly consistent read. */
    fn get(&self, world: &str) -> io::Result<Option<Lease>>;

    /** Writes in one atomic step, only if the row still equals `expected` (`None`: no row); `false` means it did not. */
    fn put_if(&self, lease: &Lease, expected: Option<&Lease>) -> io::Result<bool>;
}

/** Must succeed before the server writes the world; on any error the server must exit, not retry or force. */
pub fn acquire(
    store: &impl LeaseStore,
    world: &str,
    region: &str,
    holder: &str,
    now: u64,
) -> io::Result<Lease> {
    if ![world, region, holder].into_iter().all(is_valid_name) {
        return Err(io::Error::new(
            io::ErrorKind::InvalidInput,
            "invalid lease name",
        ));
    }
    let current = store.get(world)?;
    if let Some(held) = current.as_ref().filter(|held| now < held.expires_at) {
        return Err(refused(held));
    }
    let lease = Lease {
        world: world.to_string(),
        region: region.to_string(),
        holder: holder.to_string(),
        expires_at: now.saturating_add(LEASE_SECONDS),
    };
    if !store.put_if(&lease, current.as_ref())? {
        return Err(io::Error::other(format!(
            "lease for world {world} was taken by another server"
        )));
    }
    Ok(lease)
}

/** Renews before expiry; on any error the server must stop writing the world. */
pub fn heartbeat(store: &impl LeaseStore, lease: &Lease, now: u64) -> io::Result<Lease> {
    let renewed = Lease {
        expires_at: now.saturating_add(LEASE_SECONDS),
        ..lease.clone()
    };
    if now >= lease.expires_at || !store.put_if(&renewed, Some(lease))? {
        return Err(io::Error::other(format!(
            "lease for world {} is lost: stop writing",
            lease.world
        )));
    }
    Ok(renewed)
}

fn is_valid_name(name: &str) -> bool {
    (1..=MAX_NAME_BYTES).contains(&name.len())
        && name
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
}

fn refused(held: &Lease) -> io::Error {
    io::Error::other(format!(
        "world {} is leased to {} until {}",
        held.world, held.holder, held.expires_at
    ))
}
