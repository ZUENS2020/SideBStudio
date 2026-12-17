//! Shared search and smart-playlist grammar. Parse once per refresh, then
//! short-circuit alternatives and predicates for each candidate track.
use crate::media::Track;

pub(crate) struct Query<'a> {
    // Alternatives separated by |, each containing predicates joined by &.
    alternatives: Vec<Vec<Predicate<'a>>>,
}

struct Predicate<'a> {
    negated: bool,
    term: Term<'a>,
}

enum Term<'a> {
    Text(&'a str),
    Artist(&'a str),
    Album(&'a str),
    Extension(String),
    Lyrics,
    Plays(u32),
    MinSeconds(f32),
    MaxSeconds(f32),
    Invalid,
}

impl<'a> Term<'a> {
    fn parse(term: &'a str) -> Self {
        if matches!(term, "has:lyrics" | "有歌词") {
            Self::Lyrics
        } else if let Some(v) = term.strip_prefix("artist:") {
            Self::Artist(v)
        } else if let Some(v) = term.strip_prefix("album:") {
            Self::Album(v)
        } else if let Some(v) = term.strip_prefix("ext:") {
            Self::Extension(format!(".{v}"))
        } else if let Some(v) = term.strip_prefix("plays>=") {
            v.parse().map_or(Self::Invalid, Self::Plays)
        } else if let Some(v) = term.strip_prefix("sec>=") {
            v.parse().map_or(Self::Invalid, Self::MinSeconds)
        } else if let Some(v) = term.strip_prefix("sec<") {
            v.parse().map_or(Self::Invalid, Self::MaxSeconds)
        } else {
            Self::Text(term)
        }
    }
}

impl<'a> Predicate<'a> {
    fn parse(input: &'a str) -> Self {
        let input = input.trim();
        let stripped = input.strip_prefix('!');
        Self {
            negated: stripped.is_some(),
            term: Term::parse(stripped.unwrap_or(input).trim_start()),
        }
    }

    fn matches(&self, t: &Track, plays: &impl Fn() -> u32, lyrics: &impl Fn() -> bool) -> bool {
        let found = match &self.term {
            Term::Text(s) => [&t.title, &t.artist, &t.album]
                .into_iter()
                .any(|v| contains(v, s)),
            Term::Artist(s) => contains(&t.artist, s),
            Term::Album(s) => contains(&t.album, s),
            Term::Extension(s) => t.path.to_lowercase().ends_with(s),
            Term::Lyrics => lyrics(),
            Term::Plays(n) => plays() >= *n,
            Term::MinSeconds(n) => t.seconds >= *n,
            Term::MaxSeconds(n) => t.seconds < *n,
            Term::Invalid => false,
        };
        found != self.negated
    }
}

impl<'a> Query<'a> {
    /// The caller normalizes the query once. Preserve empty groups and
    /// negated invalid comparisons for compatibility with saved rules.
    pub fn parse(query: &'a str) -> Self {
        let alternatives = query
            .split('|')
            .map(|group| group.split('&').map(Predicate::parse).collect())
            .collect();
        Self { alternatives }
    }

    pub fn matches(&self, t: &Track, plays: impl Fn() -> u32, lyrics: impl Fn() -> bool) -> bool {
        self.alternatives.iter().any(|group| {
            group
                .iter()
                .all(|predicate| predicate.matches(t, &plays, &lyrics))
        })
    }
}

// Avoid allocations for ASCII tags, preserving Unicode case mapping elsewhere.
fn contains(value: &str, needle: &str) -> bool {
    if value.is_ascii() {
        if !needle.is_ascii() {
            return false;
        }
        return needle.is_empty()
            || value
                .as_bytes()
                .windows(needle.len())
                .any(|w| w.eq_ignore_ascii_case(needle.as_bytes()));
    }
    value.to_lowercase().contains(needle)
}

#[cfg(test)]
mod tests {
    use super::*;
    fn matches(t: &Track, input: &str, plays: u32, lyrics: bool) -> bool {
        Query::parse(&input.to_lowercase()).matches(t, || plays, || lyrics)
    }
    #[test]
    fn smart() {
        let t = Track {
            title: "夜行".into(),
            artist: "Radio".into(),
            seconds: 200.,
            ..Default::default()
        };
        assert!(matches(
            &t,
            "夜 & artist:radio & sec>=180 | plays>=5",
            0,
            false
        ));
        assert!(!matches(&t, "!夜 | plays>=2", 1, false));
        assert!(matches(&t, "夜 & has:lyrics", 0, true));
        assert!(!matches(&t, "!有歌词", 0, true));
    }

    #[test]
    fn preserves_saved_rules_and_short_circuits_unused_metadata() {
        let t = Track {
            artist: "青空".into(),
            title: "Track 8".into(),
            album: "Été".into(),
            path: "D:/音楽/song.FLAC".into(),
            ..Default::default()
        };
        assert!(matches(&t, "artist:青空 & album:ÉTÉ & ext:flac", 0, false));
        assert!(matches(&t, "!sec>=bad", 0, false));
        assert!(!matches(&t, "plays>=x", 0, true));
        assert!(matches(&t, "missing | ", 0, false));
        assert!(Query::parse("track 8 | has:lyrics & plays>=2").matches(
            &t,
            || panic!(),
            || panic!()
        ));
    }
}
