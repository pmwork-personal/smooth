//! Whose picture a cover is. A browser tells about the next video before it has its picture, and until then hands out the
//! one it had before: another tab's, as often as not.

/// Covers seen lately, and with what they came first.
#[derive(Default)]
pub struct Covers {
    known: Vec<Seen>,
    now: Option<(String, u64)>,
}
struct Seen {
    cover: u64,
    artist: String,
    album: String,
}
const KEPT: usize = 24;

impl Covers {
    /// Does this cover belong to this song? The songs of an album share one, and so may those of an artist.
    pub fn belongs(&mut self, title: &str, artist: &str, album: &str, cover: u64) -> bool {
        // The picture changed under the same song: the one before was not its own.
        if let Some((t, c)) = self.now.take() {
            if t == title && c != cover {
                self.known.retain(|s| s.cover != c || s.artist != artist);
            }
        }
        self.now = Some((title.into(), cover));
        if let Some(s) = self.known.iter().find(|s| s.cover == cover) {
            return s.artist == artist || !album.is_empty() && s.album == album;
        }
        self.known.push(Seen { cover, artist: artist.into(), album: album.into() });
        if self.known.len() > KEPT {
            self.known.remove(0);
        }
        true
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn a_video_does_not_get_the_picture_of_another() {
        let mut c = Covers::default();
        assert!(c.belongs("One", "Ann", "", 1));
        // The next one, still with the old picture, then with its own.
        assert!(!c.belongs("Two", "Bob", "", 1));
        assert!(c.belongs("Two", "Bob", "", 2));
        assert!(c.belongs("One", "Ann", "", 1));
        assert!(!c.belongs("Three", "Cy", "", 2));
    }
    #[test]
    fn songs_share_a_cover() {
        let mut c = Covers::default();
        assert!(c.belongs("One", "Ann", "Best of", 1));
        assert!(c.belongs("Two", "Bob", "Best of", 1));
        assert!(c.belongs("Three", "Ann", "", 1));
        assert!(!c.belongs("Four", "Bob", "", 1));
    }
    #[test]
    fn a_wrong_first_guess_is_taken_back() {
        let mut c = Covers::default();
        // Smooth was started while the browser was still late.
        assert!(c.belongs("Two", "Bob", "", 1));
        assert!(c.belongs("Two", "Bob", "", 1));
        assert!(c.belongs("Two", "Bob", "", 2));
        assert!(c.belongs("One", "Ann", "", 1));
    }
}
