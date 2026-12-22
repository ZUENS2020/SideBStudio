//! Reconcile already-aligned bilingual cues with a different edition of the
//! original. Clock proximity alone never authorizes transferring a translation.
use super::Sheet;

struct Line {
    index: usize,
    key: String,
    start: f32,
}

fn lines(sheet: &Sheet) -> Vec<Line> {
    sheet
        .cues
        .iter()
        .enumerate()
        .filter(|(_, c)| !c.dots && !c.backing)
        .filter_map(|(index, cue)| {
            let key: String = cue
                .text
                .chars()
                .filter(|c| c.is_alphanumeric())
                .flat_map(char::to_lowercase)
                .collect();
            (!key.is_empty()).then_some(Line {
                index,
                key,
                start: cue.start,
            })
        })
        .collect()
}

// A source can divide a phrase across two cues where the other uses one.
// Match exact consecutive text, bounded in both cue count and elapsed time.
fn span(a: &[Line], b: &[Line]) -> Option<(usize, usize)> {
    if (a[0].start - b[0].start).abs() > 2.0 {
        return None;
    }
    [(1, 1), (2, 1), (1, 2), (3, 1), (1, 3)]
        .into_iter()
        .find(|&(n, m)| {
            a.len() >= n
                && b.len() >= m
                && a[n - 1].start - a[0].start <= 8.0
                && b[m - 1].start - b[0].start <= 8.0
                && a[..n]
                    .iter()
                    .flat_map(|l| l.key.bytes())
                    .eq(b[..m].iter().flat_map(|l| l.key.bytes()))
        })
}

pub(super) fn merge(original: &Sheet, remote: &Sheet) -> Option<Sheet> {
    if original.plain || remote.plain || !remote.bilingual() {
        return None;
    }
    let local = lines(original);
    let source = lines(remote);
    let (mut i, mut j) = (0, 0);
    let (mut matched, mut confirmed) = (0, 0);
    let mut edits = Vec::new();
    while i < local.len() && j < source.len() {
        let (a, b) = (&local[i..], &source[j..]);
        if let Some((n, m)) = span(a, b) {
            let translations = b[..m]
                .iter()
                .map(|line| remote.cues[line.index].secondary.trim());
            if translations.clone().all(|t| !t.is_empty()) {
                let text = translations.collect::<Vec<_>>().join(" ");
                if text.len() <= 65536 {
                    for line in &a[..n] {
                        let cue = &original.cues[line.index];
                        if cue.secondary.is_empty() && cue.text.trim() != text {
                            edits.push((line.index, text.clone()));
                        }
                    }
                }
            }
            matched += n;
            confirmed += m;
            i += n;
            j += m;
        } else if a[0].start < b[0].start {
            i += 1;
        } else {
            j += 1;
        }
    }
    // Reject similar choruses on different recordings. Only change secondary
    // text after validating coverage in *both* editions.
    if edits.is_empty() || matched * 2 < local.len() || confirmed * 2 < source.len() {
        return None;
    }
    let mut result = original.clone();
    for (index, text) in edits {
        result.cues[index].secondary = text;
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::lyrics::{Cue, Word};

    fn sheet(items: &[(f32, &str, &str)]) -> Sheet {
        Sheet {
            plain: false,
            cues: items
                .iter()
                .map(|&(start, text, tr)| Cue {
                    start,
                    end: start + 1.,
                    text: text.into(),
                    secondary: tr.into(),
                    ..Default::default()
                })
                .collect(),
        }
    }

    #[test]
    fn preserve_words_clocks_and_manually_translated_lines() {
        let mut a = sheet(&[(1., "One!", ""), (3., "two", "手工"), (6., "One", "")]);
        a.cues[0].words.push(Word {
            bytes: 0..3,
            start: 1.,
            end: 1.7,
        });
        let b = sheet(&[(1.6, "one", "一"), (3., "TWO", "二"), (6.8, "One", "再一")]);
        let merged = merge(&a, &b).unwrap();
        assert_eq!(merged.cues[0].start, 1.);
        assert_eq!(merged.cues[0].text, "One!");
        assert_eq!(merged.cues[0].words[0].end, 1.7);
        assert_eq!(merged.cues[0].secondary, "一");
        assert_eq!(merged.cues[1].secondary, "手工");
        assert_eq!(merged.cues[2].secondary, "再一");
        assert!(a.cues[0].secondary.is_empty());
    }

    #[test]
    fn align_split_phrases_in_both_directions() {
        let a = sheet(&[(1., "Good", ""), (2., "day", ""), (5., "朝の光", "")]);
        let b = sheet(&[
            (0.8, "Good day", "你好"),
            (5.2, "朝の", "清晨"),
            (6., "光", "阳光"),
        ]);
        let c = merge(&a, &b).unwrap();
        assert_eq!(
            c.cues
                .iter()
                .map(|l| l.secondary.as_str())
                .collect::<Vec<_>>(),
            ["你好", "你好", "清晨 阳光"]
        );
    }

    #[test]
    fn refuse_unrelated_versions_unreliable_clocks_and_empty_translations() {
        let a = sheet(&[(1., "Echo", ""), (3., "In", ""), (5., "Time", "")]);
        assert!(
            merge(
                &a,
                &sheet(&[(1., "Echo", "回声"), (3., "a", "一"), (5., "hall", "厅")])
            )
            .is_none()
        );
        assert!(
            merge(
                &a,
                &sheet(&[
                    (11., "Echo", "回声"),
                    (13., "In", "在"),
                    (15., "Time", "时间")
                ])
            )
            .is_none()
        );
        assert!(merge(&a, &a).is_none());
    }
}
