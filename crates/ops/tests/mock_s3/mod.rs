//! Mock of the AWS S3 store: a local folder that, like a conditional S3 put, refuses to overwrite a key.

use std::fs::{self, File};
use std::io::{self, Write};
use std::path::PathBuf;
use talus_ops::retention::RetentionStore;
use talus_ops::s3::ObjectStore;

pub struct MockS3Store {
    pub root: PathBuf,
}

impl ObjectStore for MockS3Store {
    fn put_new(&self, key: &str, source: &std::path::Path) -> io::Result<()> {
        let target = self.root.join(key);
        fs::create_dir_all(target.parent().unwrap())?;
        io::copy(&mut File::open(source)?, &mut File::create_new(target)?)?;
        Ok(())
    }

    fn get(&self, key: &str, destination: &std::path::Path) -> io::Result<()> {
        io::copy(
            &mut File::open(self.root.join(key))?,
            &mut File::create_new(destination)?,
        )?;
        Ok(())
    }
}

/** Records each tagged prefix as a line of `.expired-tags`; the lifecycle test deletes those. */
impl RetentionStore for MockS3Store {
    fn tag(&self, prefix: &str, _key: &str, _value: &str) -> io::Result<()> {
        let mut tags = File::options()
            .create(true)
            .append(true)
            .open(self.root.join(".expired-tags"))?;
        writeln!(tags, "{prefix}")
    }
}
