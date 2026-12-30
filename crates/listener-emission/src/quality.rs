//! Detection marks a suspect answer without correcting or discarding its text.
use meta_signal_listener::RepeatLimit;

pub fn valid_repeat_limit(limit: &RepeatLimit) -> bool {
    limit.repeat_count.0 >= 2 && limit.max_phrase_words.0 > 0
}

pub fn repeated_phrase(text: &str, limit: &RepeatLimit) -> bool {
    let Ok(copies) = usize::try_from(limit.repeat_count.0) else {
        return false;
    };
    let Ok(max_words) = usize::try_from(limit.max_phrase_words.0) else {
        return false;
    };
    let words: Vec<_> = text
        .split(|character: char| !character.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .map(str::to_lowercase)
        .collect();
    if copies < 2 {
        return false;
    }
    // At any width, a run matching the words a whole phrase earlier is a
    // consecutive repetition. Bound the widths by the policy and available text.
    (1..=max_words.min(words.len() / copies)).any(|width| {
        let required = width * (copies - 1);
        let mut run = 0;
        words.iter().zip(&words[width..]).any(|(prior, later)| {
            run = if prior == later { run + 1 } else { 0 };
            run >= required
        })
    })
}
