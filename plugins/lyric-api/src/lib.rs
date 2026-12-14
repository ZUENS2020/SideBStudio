//! Value types shared by the reading view and lyric workers. No parsers.
use serde::{Deserialize, Serialize};
use std::ops::Range;
#[derive(Serialize, Deserialize, Debug, Clone)]
pub struct Word {
    pub bytes: Range<usize>,
    pub start: f32,
    pub end: f32,
}
#[derive(Serialize, Deserialize, Debug, Clone, Default)]
pub struct Cue {
    pub start: f32,
    pub end: f32,
    pub text: String,
    pub words: Vec<Word>,
    pub secondary: String,
    pub right: bool,
    pub backing: bool,
    pub dots: bool,
}
#[derive(Serialize, Deserialize, Debug, Default, Clone)]
pub struct Sheet {
    pub cues: Vec<Cue>,
    pub plain: bool,
}
impl Sheet {
    pub fn active(&self, time: f32) -> usize {
        if self.plain {
            return 0;
        }
        self.cues
            .partition_point(|c| c.start <= time)
            .saturating_sub(1)
    }
    pub fn bilingual(&self) -> bool {
        self.cues.iter().any(|c| !c.secondary.is_empty())
    }
}

#[derive(Serialize, Deserialize, Default, Clone, Debug)]
pub struct Bundle {
    pub sheet: Sheet,
    #[serde(default)]
    pub translation: Option<Sheet>,
}
impl Sheet {
    pub fn valid(&self) -> bool {
        let mut last = 0.;
        self.cues.len() <= 20000
            && self.cues.iter().all(|c| {
                let ok = c.start >= last
                    && c.end >= c.start
                    && c.end <= 172800.
                    && c.text.len() <= 65536
                    && c.secondary.len() <= 65536
                    && c.words.len() <= 16384
                    && c.words.iter().all(|w| {
                        w.start >= 0.
                            && w.end >= w.start
                            && w.end <= 172800.
                            && c.text.get(w.bytes.clone()).is_some()
                    });
                last = c.start;
                ok
            })
    }
}

#[derive(Serialize, Deserialize, Clone, Default, Debug)]
#[serde(default)]
pub struct Lookup {
    pub title: String,
    pub artist: String,
    pub directory: String,
}
