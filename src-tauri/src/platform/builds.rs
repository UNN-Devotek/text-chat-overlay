use std::{
    fs::File,
    io::{self, BufRead, BufReader},
    path::Path,
    time::Duration,
};

/// Longer than an ordered quit of the overlay takes at most.
pub const CLOSE_LIMIT: Duration = Duration::from_secs(15);

/// Tells whether two programs are the same build. Dev builds share their version number.
pub fn is_same(a: &Path, b: &Path) -> io::Result<bool> {
    let (a, b) = (File::open(a)?, File::open(b)?);
    if a.metadata()?.len() != b.metadata()?.len() {
        return Ok(false);
    }
    let (mut a, mut b) = (BufReader::new(a), BufReader::new(b));
    loop {
        let (left, right) = (a.fill_buf()?, b.fill_buf()?);
        let length = left.len().min(right.len());
        if length == 0 {
            return Ok(left.len() == right.len());
        }
        if left[..length] != right[..length] {
            return Ok(false);
        }
        a.consume(length);
        b.consume(length);
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use super::is_same;

    #[test]
    fn builds_differ_by_length_or_content() {
        let folder = std::env::temp_dir().join(format!("tco-builds-{}", std::process::id()));
        fs::create_dir_all(&folder).unwrap();
        let file = |name: &str, bytes: &[u8]| {
            let path = folder.join(name);
            fs::write(&path, bytes).unwrap();
            path
        };
        let long = vec![7; 20_000];
        let mut other = long.clone();
        other[19_999] = 8;
        let first = file("first", &long);
        assert!(is_same(&first, &file("copy", &long)).unwrap());
        assert!(!is_same(&first, &file("other", &other)).unwrap());
        assert!(!is_same(&first, &file("short", &long[1..])).unwrap());
        assert!(is_same(&first, &folder.join("missing")).is_err());
        fs::remove_dir_all(folder).unwrap();
    }
}
