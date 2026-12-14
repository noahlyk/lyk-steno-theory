//! How short: the brevity steps (`[[brevity]]` in the rules) that write a word in fewer strokes
//! than its plain reading, down to one-stroke skeletons. See `site/reference/brevity.json`.

use super::{Group, Rules, Shortening, Split, Step, Syllable, plain};
use crate::stroke::Stroke;

/// A word's vowel-key outline (see [`Rules::weak_lead`]).
#[derive(Debug, Clone)]
pub struct WeakLead {
    pub outline: Vec<Stroke>,
    pub split: Split,
    /// The first vowel is unstressed and the rest is written as a word of its own would be (it
    /// has a vowel, and its first consonants start a syllable): only such an outline may become
    /// the word's own in place of a `*` dodge. Only such an outline's split is recorded for the
    /// short notation: the others (keys pressed together may overlap) would change how the table
    /// writes other words' keys
    pub classic: bool,
}

impl Rules {
    /// The shortening steps, in the order they are tried.
    pub fn brevity(&self) -> &[Shortening] {
        &self.brevity
    }

    /// The shorter outlines a shortening step gives a word of several syllables.
    pub fn shorten(&self, step: Shortening, word: &str, sounds: &[String]) -> Vec<Vec<Stroke>> {
        self.shorten_split(step, word, sounds).into_iter().map(|(outline, _)| outline).collect()
    }

    /// [`Self::shorten`], each outline with the groups its strokes were written with.
    pub fn shorten_split(&self, step: Shortening, word: &str, sounds: &[String]) -> Vec<(Vec<Stroke>, Split)> {
        let syllables = sounds
            .iter()
            .filter(|s| s.ends_with(|c: char| c.is_ascii_digit()))
            .count();
        if syllables < step.min_syllables {
            return Vec::new();
        }
        match step.step {
            Step::Lead | Step::Lean => self.leading(step.step, word, sounds).into_iter().collect(),
            Step::Fold => self
                .outline_folded_split(word, sounds, false, true)
                .into_iter()
                .collect(),
            Step::Pr => self.pr_split(word, sounds).map(|(stroke, groups)| (vec![stroke], vec![groups])).into_iter().collect(),
            Step::Skeleton | Step::Shell | Step::Ends => self
                .skeletons_split(word, sounds, step.any)
                .into_iter()
                .filter(|(kind, vowel, _, _)| *kind == step.step && *vowel == step.vowel)
                .map(|(_, _, stroke, groups)| (vec![stroke], vec![groups]))
                .collect(),
        }
    }

    /// A word of several syllables as one stroke: the consonants that start it, then consonants
    /// after its first vowel folded onto the right hand, with the stressed vowel or without. Which
    /// consonants depends on the step: all of them, those of the stressed and last syllables, or
    /// those of the last syllable only.
    #[cfg(test)]
    pub fn skeletons(&self, word: &str, sounds: &[String]) -> Vec<(Step, bool, Stroke)> {
        self.skeletons_split(word, sounds, false).into_iter().map(|(step, vowel, stroke, _)| (step, vowel, stroke)).collect()
    }

    /// The one-stroke skeletons, with the consonants allowed out of steno order (`any`) or not,
    /// each stroke with the groups it was written with.
    fn skeletons_split(&self, word: &str, sounds: &[String], any: bool) -> Vec<(Step, bool, Stroke, Vec<Group>)> {
        let labelled = self.label(word, sounds);
        let (prefix, skip) = self.prefix(word, &labelled).unzip();
        let Some(syllables) = self.syllables(&labelled[skip.unwrap_or(0)..]) else {
            return Vec::new();
        };
        if syllables.len() + usize::from(prefix.is_some()) < 2 {
            return Vec::new();
        }
        let prefix_group = prefix.map(|p| (p, labelled[..skip.unwrap_or(0)].to_vec()));
        self.skeletons_of(&syllables, prefix_group, any)
    }

    /// [`Self::skeletons_split`] for syllables already cut, with the prefix stroke and its sounds
    /// if there is one.
    fn skeletons_of(&self, syllables: &[Syllable], prefix_group: Option<(Stroke, Vec<String>)>, any: bool) -> Vec<(Step, bool, Stroke, Vec<Group>)> {
        let prefix = prefix_group.as_ref().map(|(p, _)| *p);
        let Some((onset, start, onset_right, onset_groups)) = self.skeleton_left(syllables) else { return Vec::new() };
        let onset = Stroke(onset.0 | prefix.map_or(0, |p| p.0));
        let mut left_groups: Vec<Group> = Vec::new();
        if let Some((p, sounds)) = prefix_group {
            left_groups.push((p.0 & !Stroke::STAR, sounds));
        }
        left_groups.extend(onset_groups);
        let syllables = &syllables[start..];
        let stress = syllables.iter().position(|s| s.vowel.ends_with('1')).unwrap_or(0);
        let choices = skeleton_choices(syllables, stress, onset_right);

        // The vowel of the syllable with the main stress
        let key = syllables[stress].vowel.as_str();
        let vowel = self
            .vowel
            .get(key)
            .or_else(|| {
                self.vowel
                    .get(key.trim_end_matches(|c: char| c.is_ascii_digit()))
            })
            .or_else(|| self.vowel.get(plain(key)))
            .copied();

        let mut found: Vec<(Step, bool, Stroke, Vec<Group>)> = Vec::new();
        for (step, rest) in choices {
            // The consonants in steno order, as they are read; a form with no left hand and no
            // vowel is not offered
            let Some((coda, coda_groups)) = Self::consonant_groups(&rest, &self.coda, &self.coda_cluster, any) else {
                continue;
            };
            if coda.is_empty() {
                continue;
            }
            if onset.is_empty() {
                continue;
            }
            let bare = Stroke(onset.0 | coda.0);
            let mut groups = left_groups.clone();
            groups.extend(coda_groups.iter().cloned());
            found.push((step, false, bare, groups));
            if let Some(vowel) = vowel
                && vowel.0 & coda.0 & Stroke::STAR == 0
            {
                let mut groups = left_groups.clone();
                groups.push((vowel.0 & !Stroke::STAR, vec![key.to_owned()]));
                groups.extend(coda_groups);
                found.push((step, true, Stroke(bare.0 | vowel.0), groups));
            }
        }
        found
    }

    /// The outlines the `lead` and `lean` steps give a word: an unstressed first syllable is not
    /// written as a syllable. `lead` drops one that is only a vowel (`about` PWOUT, `again`
    /// TKPWEPB); `lean` puts the consonants of one onto the left hand of the next stroke when
    /// they come before its own keys (`believe` PWHRAOEF, `deliver` TKHREUFR).
    pub(super) fn leading(&self, step: Step, word: &str, sounds: &[String]) -> Option<(Vec<Stroke>, Split)> {
        let labelled = self.label(word, sounds);
        if self.prefix(word, &labelled).is_some() {
            return None;
        }
        let syllables = self.syllables(&labelled)?;
        let first = syllables.first()?;
        if syllables.len() < 2 || !first.vowel.ends_with('0') {
            return None;
        }
        let mut consonants = first.onset.clone();
        consonants.extend(first.coda.iter().cloned());
        let (mut rest, mut split): (Vec<Stroke>, Split) = self.strokes_groups(&syllables[1..], self.fold_any)?.into_iter().unzip();
        match step {
            Step::Lead if consonants.is_empty() => Some((rest, split)),
            Step::Lean if !consonants.is_empty() => {
                let (keys, groups) = Self::consonant_groups(&consonants, &self.onset, &self.onset_cluster, false)?;
                let next = rest.first_mut()?;
                let own = Stroke(next.0 & Stroke::LEFT);
                let in_order = match (keys.highest(), own.lowest()) {
                    (Some(high), Some(low)) => high <= low,
                    _ => true,
                };
                if !in_order {
                    return None;
                }
                next.0 |= keys.0;
                let first = split.first_mut()?;
                first.splice(0..0, groups);
                Some((rest, split))
            }
            _ => None,
        }
    }

    /// A vowel-first word's first vowel and the sounds after it (an `ER` first leaves its `R` to
    /// them); `None` when it does not start with a vowel or nothing follows it.
    fn weak_rest(&self, word: &str, sounds: &[String]) -> Option<(String, Vec<String>)> {
        let first = sounds.first().filter(|s| s.ends_with(|c: char| c.is_ascii_digit()))?;
        let labelled = self.label(word, sounds);
        let mut rest: Vec<String> = labelled[1..].to_vec();
        if plain(first) == "ER" {
            rest.insert(0, "R".to_owned());
        }
        if rest.is_empty() {
            return None;
        }
        Some((first.clone(), rest))
    }

    /// The vowel key's outline with the rest in one stroke: `ə` plus the rest's skeleton, its
    /// first consonants, its stressed vowel and every consonant after it (`intuitive`
    /// `əTPHAOUTF`), the form the skeleton step gives any long word; where they do not fit one
    /// stroke, the consonants of its stressed and last syllables (`analysis` `əNALS`). Only for a
    /// rest of two syllables or more; `None` where neither fits one stroke.
    pub fn weak_skeleton(&self, word: &str, sounds: &[String]) -> Option<WeakLead> {
        let is_vowel = |s: &String| s.ends_with(|c: char| c.is_ascii_digit());
        let (first, rest) = self.weak_rest(word, sounds)?;
        if rest.iter().filter(|s| is_vowel(s)).count() < 2 {
            return None;
        }
        let mut syllables = self.syllables(&rest)?;
        let onset: Vec<&str> = syllables.first()?.onset.iter().map(|s| plain(s)).collect();
        let mut classic = first.ends_with('0');
        let lead = if onset.is_empty() || self.onsets.contains(&onset.join(" ")) {
            None
        } else {
            // Consonants that start no syllable are pressed together, as `weak_lead` does, before a
            // stressed vowel
            if !syllables.first()?.vowel.ends_with('1') {
                return None;
            }
            classic = false;
            let onset = std::mem::take(&mut syllables.first_mut()?.onset);
            let (keys, _, _) = Self::shared_groups(&onset, &self.onset, &self.onset_cluster)?;
            if keys.0 & !(Stroke::LEFT | Stroke::STAR) != 0 {
                return None;
            }
            Some((Stroke(keys.0 & !Stroke::STAR), onset))
        };
        // A consonant already in the stroke is not pressed again (`analysis`'s second `S`)
        let mut seen: Vec<String> = Vec::new();
        for (at, syllable) in syllables.iter_mut().enumerate() {
            let mut fresh = |sounds: &mut Vec<String>, drop: bool| {
                sounds.retain(|s| {
                    let new = !seen.iter().any(|p| p == plain(s));
                    seen.push(plain(s).to_owned());
                    new || !drop
                });
            };
            fresh(&mut syllable.onset, at > 0);
            fresh(&mut syllable.coda, true);
        }
        // All the consonants, else those of the stressed and last syllables; the stressed vowel stays
        let found = self.skeletons_of(&syllables, lead, true);
        let (_, _, mut stroke, mut groups) = [Step::Skeleton, Step::Shell]
            .into_iter()
            .find_map(|want| found.iter().find(|(step, vowel, _, _)| *step == want && *vowel))
            .cloned()?;
        stroke.0 |= Stroke::WEAK;
        groups.first_mut()?.0 |= Stroke::WEAK;
        Some(WeakLead { outline: vec![stroke], split: vec![groups], classic })
    }

    /// The vowel key's outline for a word that starts with a vowel: that vowel is the key `ə`, and
    /// the rest of the word's sounds are written plainly (`away` `əWĀ`, `apart` `əPART`). An `ER`
    /// first leaves its R to the rest (`arrest`, `ER0 EH1 S T`, is `əREFT`). The rest's first
    /// consonants are its first stroke's left hand; when they start no syllable (`accept`'s `K S`,
    /// `enter`'s `N T`), they are pressed together all the same, each one's keys in steno order, a
    /// key already down adding nothing (`accept` `əSKEPT`, `enter` `əNER`). A rest with no vowel is
    /// that stroke's right hand (`add` `ə-D`, `ask` `ə-SK`). `None` when the first sound is no
    /// vowel, nothing follows it, or the rest can't be written. The join key is not yet set on the
    /// strokes after the first. See `site/reference/vowel-key.json`.
    pub fn weak_lead(&self, word: &str, sounds: &[String]) -> Option<WeakLead> {
        let is_vowel = |s: &String| s.ends_with(|c: char| c.is_ascii_digit());
        let (first, rest) = self.weak_rest(word, sounds)?;
        // The rest written as a word of its own with an onset a syllable can start with: what an
        // unstressed first vowel makes the word's own outline in place of a `*` dodge
        let mut classic = first.ends_with('0');
        let mut groups: Vec<(Stroke, Vec<Group>)> = if rest.iter().any(is_vowel) {
            let mut syllables = self.syllables(&rest)?;
            let onset: Vec<&str> = syllables.first()?.onset.iter().map(|s| plain(s)).collect();
            if onset.is_empty() || self.onsets.contains(&onset.join(" ")) {
                self.strokes_groups(&syllables, self.fold_any)?
            } else {
                classic = false;
                let onset = std::mem::take(&mut syllables.first_mut()?.onset);
                let (keys, _, onset_groups) = Self::shared_groups(&onset, &self.onset, &self.onset_cluster)?;
                let mut strokes = self.strokes_groups(&syllables, self.fold_any)?;
                let (stroke, groups) = strokes.first_mut()?;
                if keys.0 & !(Stroke::LEFT | Stroke::STAR) != 0 || stroke.0 & keys.0 & !Stroke::STAR != 0 {
                    return None;
                }
                stroke.0 |= keys.0;
                groups.splice(0..0, onset_groups);
                strokes
            }
        } else {
            classic = false;
            let syllable = Syllable { onset: Vec::new(), vowel: String::new(), coda: rest };
            let (stroke, _, groups) = self
                .stroke_groups(&syllable, false, false)
                .or_else(|| self.stroke_groups(&syllable, true, false))
                .or_else(|| self.stroke_groups(&syllable, false, true))?;
            vec![(stroke, groups)]
        };
        groups.first_mut()?.0.0 |= Stroke::WEAK;
        let (outline, split): (Vec<Stroke>, Split) = groups.into_iter().unzip();
        Some(WeakLead { outline, split, classic })
    }

    /// The `pr` step (`site/reference/pr-words.json`): a word of two syllables or more spelt
    /// *pr-* that starts with the sounds P R, or spelt *per-*/*pur-* that starts with P and an
    /// `ER`, in one stroke. The left hand is its first consonants (`PR`, or `P`); the vowel is the
    /// stressed vowel; the right hand is every consonant after the first vowel (the `R` of a first
    /// `ER` among them), keys already down not pressed again. Where they do not land in steno order,
    /// the stressed syllable's first consonants are left out when that puts fewer out of order
    /// (`production` PRUBGS, not `PRUBGSD`), at most two out of order either way.
    pub(super) fn pr_split(&self, word: &str, sounds: &[String]) -> Option<(Stroke, Vec<Group>)> {
        let labelled = self.label(word, sounds);
        let syllables = self.syllables(&labelled)?;
        let first = syllables.first()?;
        if syllables.len() < 2 {
            return None;
        }
        let onset: Vec<&str> = first.onset.iter().map(|s| plain(s)).collect();
        let pr = onset == ["P", "R"] && word.starts_with("pr");
        let per = onset == ["P"] && plain(&first.vowel) == "ER" && (word.starts_with("per") || word.starts_with("pur"));
        if !pr && !per {
            return None;
        }
        let (left, mut groups) = Self::consonant_groups(&first.onset, &self.onset, &self.onset_cluster, false)?;
        let stress = syllables.iter().position(|s| s.vowel.ends_with('1')).unwrap_or(0);
        // The stressed vowel as it is heard; an r-coloured one and the vowel of *form* as they are
        // spelt (`ER.er` E, `ER.ir` EU, `AO.o` O), the way every outline writes them
        let key = syllables[stress].vowel.as_str();
        let vowel = if matches!(plain(key), "ER" | "AO") {
            self.vowel.get(key.trim_end_matches(|c: char| c.is_ascii_digit())).or_else(|| self.vowel.get(plain(key)))
        } else {
            self.vowel.get(plain(key))
        }
        .copied()?;
        // Every consonant after the first vowel, and where the stressed syllable's own start
        // consonants are among them
        let mut after = consonants_of(first, false);
        let mut stressed_onset = after.len()..after.len();
        for (at, syllable) in syllables.iter().enumerate().skip(1) {
            let consonants = consonants_of(syllable, true);
            if at == stress {
                let onset = syllable.onset.iter().filter(|s| plain(s) != "Y").count();
                stressed_onset = after.len()..after.len() + onset;
            }
            after.extend(consonants);
        }
        let full = Self::shared_groups(&after, &self.coda, &self.coda_cluster);
        let mut fewer = after.clone();
        fewer.drain(stressed_onset.clone());
        let without = if stressed_onset.is_empty() { None } else { Self::shared_groups(&fewer, &self.coda, &self.coda_cluster) };
        // The fewest consonants out of order; on a tie, the stressed syllable's onset stays
        let (coda, _, coda_groups) = match (full, without) {
            (Some(full), Some(without)) if without.1 < full.1 => without,
            (Some(full), _) => full,
            (None, without) => without?,
        };
        if coda.is_empty() || vowel.0 & coda.0 & Stroke::STAR != 0 {
            return None;
        }
        groups.push((vowel.0 & !Stroke::STAR, vec![key.to_owned()]));
        groups.extend(coda_groups);
        Some((Stroke(left.0 | vowel.0 | coda.0), groups))
    }

    /// A skeleton's left hand, the first syllable it keeps, and whether that syllable's own onset
    /// goes on the right hand with the rest. An unstressed first syllable is not a syllable here:
    /// its consonants are the left hand (`in-` TPH, `be-` PW) and the next syllable's onset joins
    /// them when it comes after in order (`believe` PWHR); with no consonants it is dropped
    /// (`opinion` P-PB). `None` when the first kept onset can't be written.
    fn skeleton_left(&self, syllables: &[Syllable]) -> Option<(Stroke, usize, bool, Vec<Group>)> {
        let in_order = |a: Stroke, b: Stroke| match (a.highest(), b.lowest()) {
            (Some(high), Some(low)) => high <= low,
            _ => true,
        };
        let left = |sounds: &[String]| Self::consonant_groups(sounds, &self.onset, &self.onset_cluster, false);
        if syllables.len() >= 2 && syllables[0].vowel.ends_with('0') {
            let lead = &syllables[0];
            let coda: Vec<String> = lead.coda.iter().filter(|s| plain(s) != "Y").cloned().collect();
            let (mut keys, mut groups) = left(&lead.onset).unwrap_or_default();
            if let Some((c, more)) = left(&coda)
                && in_order(keys, c)
            {
                keys.0 |= c.0;
                groups.extend(more);
            }
            match left(&syllables[1].onset) {
                Some((next, more)) if in_order(keys, next) => {
                    groups.extend(more);
                    return Some((Stroke(keys.0 | next.0), 1, false, groups));
                }
                _ if keys.is_empty() => {}
                _ => return Some((keys, 1, true, groups)),
            }
        }
        let (keys, groups) = left(&syllables[0].onset)?;
        Some((keys, 0, false, groups))
    }
}

/// The consonants of a syllable, in order, with the `R` a reduced `ER` hides and without the glide
/// `Y` of `opinion`, `brilliant`.
fn consonants_of(syllable: &Syllable, with_onset: bool) -> Vec<String> {
    let mut sounds: Vec<String> = Vec::new();
    if with_onset {
        sounds.extend(syllable.onset.iter().cloned());
    }
    if plain(&syllable.vowel) == "ER" {
        sounds.push("R".into());
    }
    sounds.extend(syllable.coda.iter().cloned());
    sounds.retain(|s| plain(s) != "Y");
    sounds
}

/// Which consonants each one-stroke step keeps, from the most to the fewest: all of them
/// (`skeleton`), those of the stressed and last syllables (`shell`), those of the last only
/// (`ends`).
fn skeleton_choices(syllables: &[Syllable], stress: usize, onset_right: bool) -> Vec<(Step, Vec<String>)> {
    let last = syllables.len() - 1;
    let first_coda = consonants_of(&syllables[0], onset_right);
    let mut all = first_coda.clone();
    for syllable in &syllables[1..] {
        all.extend(consonants_of(syllable, true));
    }
    let mut some = if stress == 0 { first_coda } else { consonants_of(&syllables[stress], true) };
    if last > stress {
        some.extend(consonants_of(&syllables[last], true));
    }
    let mut choices = vec![(Step::Skeleton, all), (Step::Shell, some)];
    if last > 0 {
        choices.push((Step::Ends, consonants_of(&syllables[last], true)));
    }
    choices
}
