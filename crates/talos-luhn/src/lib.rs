//! Luhn++: deterministic extractive summarisation, no model and no
//! dependencies.
//!
//! Classic Luhn (1958) scores a sentence by how often its significant
//! words occur in the whole text. The Luhn+ variant this ports (Dédalo's
//! `transform.summarize`) adds Spanish and English stopwords, length
//! normalisation by the square root of the significant-word count, a lead
//! bias for the opening sentences and a soft MMR pass: once a sentence is
//! chosen, its words count less, so the next pick covers new ground.
//!
//! Luhn++ changes what Luhn+ threw away. Figures, dates and proper names
//! score instead of being excluded: in an encyclopaedia article or a
//! compacted conversation the sentence carrying the year, the amount or
//! the name is usually the one worth keeping. It also summarises by
//! section ([`summarize_sections`]): a quota per section under a global
//! cap, so a long article is covered across its sections instead of only
//! where it is densest. That is the shape a Wikipedia or ZIM article
//! already has, and the shape a pasted text or a fetched page can be cut
//! into.
//!
//! Everything is a pure function of the input: same text, same summary.

use std::collections::{HashMap, HashSet};

/// How a summary is picked.
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct Options {
    /// How many sentences to pick at most, across all sections.
    pub sentences: usize,
    /// Extra weight for a section's opening sentences: the first scores
    /// `1 + lead_bias`, the second `1 + lead_bias / 2`, the third
    /// `1 + lead_bias / 5`. `0.0` turns the bias off; encyclopaedia
    /// articles want less of it than news, whose lead carries the story.
    pub lead_bias: f64,
    /// Score added per figure in a sentence (a token carrying a digit;
    /// a four-digit year counts twice). `0.0` ignores figures, as Luhn+
    /// did.
    pub figure_weight: f64,
    /// Score added per proper name in a sentence (a capitalised word
    /// that does not open the sentence, or an acronym).
    pub name_weight: f64,
    /// How much a chosen sentence's words are discounted for the picks
    /// that follow, from `0.0` (no diversity pressure) to `1.0` (its
    /// words stop counting entirely).
    pub diversity: f64,
}

impl Options {
    /// The defaults with a sentence target: lead bias `0.5` (Dédalo's
    /// 1.5 / 1.25 / 1.1), figures worth `1.5`, names `0.75`, diversity
    /// `0.5`.
    #[must_use]
    pub fn new(sentences: usize) -> Self {
        Self {
            sentences,
            ..Self::default()
        }
    }
}

impl Default for Options {
    fn default() -> Self {
        Self {
            sentences: 6,
            lead_bias: 0.5,
            figure_weight: 1.5,
            name_weight: 0.75,
            diversity: 0.5,
        }
    }
}

/// One titled part of a text: an article section, a page heading's body.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Section<'a> {
    /// The section's title; may be empty for a lead with no heading.
    pub title: &'a str,
    /// The section's plain text.
    pub text: &'a str,
}

/// The sentences picked from one section, in their original order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SectionSummary {
    /// The section's title, as given.
    pub title: String,
    /// The picked sentences, in their original order.
    pub sentences: Vec<String>,
}

/// Summarises plain `text` to at most `options.sentences` sentences, in
/// their original order. Empty or whitespace-only text summarises to
/// nothing; text shorter than the target comes back whole.
#[must_use]
pub fn summarize(text: &str, options: &Options) -> Vec<String> {
    let sections = [Section { title: "", text }];
    summarize_sections(&sections, usize::MAX, options)
        .into_iter()
        .flat_map(|summary| summary.sentences)
        .collect()
}

/// Summarises titled `sections` with a quota of `per_section` sentences
/// each, under the global cap of `options.sentences`. Word frequencies
/// and the diversity discount are shared across sections, and picks are
/// made globally by score, so the cap is spent on the strongest sections
/// rather than the first ones. Sections nothing was picked from are left
/// out; the rest keep their order, as do the sentences inside them.
#[must_use]
pub fn summarize_sections(
    sections: &[Section<'_>],
    per_section: usize,
    options: &Options,
) -> Vec<SectionSummary> {
    if options.sentences == 0 || per_section == 0 {
        return Vec::new();
    }
    let mut candidates: Vec<Candidate> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    for (section, part) in sections.iter().enumerate() {
        let mut position = 0;
        for sentence in split_sentences(part.text) {
            // The same sentence twice (a caption repeated in the body, a
            // refrain) is one candidate, at its first place.
            if !seen.insert(sentence.to_lowercase()) {
                continue;
            }
            candidates.push(Candidate::new(sentence, section, position));
            position += 1;
        }
    }
    // Headings and fragments are not summary material, unless filtering
    // them would leave nothing (a one-line text still summarises).
    if candidates.iter().any(|c| c.words_total >= 4) {
        candidates.retain(|c| c.words_total >= 4);
    }
    if candidates.is_empty() {
        return Vec::new();
    }

    let mut frequency: HashMap<&str, f64> = HashMap::new();
    for candidate in &candidates {
        for word in &candidate.words {
            *frequency.entry(word.as_str()).or_insert(0.0) += 1.0;
        }
    }

    let target = options.sentences.min(candidates.len());
    let mut picked: Vec<bool> = vec![false; candidates.len()];
    let mut per_section_picked: Vec<usize> = vec![0; sections.len()];
    let discount = 1.0 - options.diversity.clamp(0.0, 1.0);
    for _ in 0..target {
        let mut best: Option<(usize, f64)> = None;
        for (index, candidate) in candidates.iter().enumerate() {
            if picked[index] || per_section_picked[candidate.section] >= per_section {
                continue;
            }
            let score = candidate.score(&frequency, options);
            if best.is_none_or(|(_, best_score)| score > best_score) {
                best = Some((index, score));
            }
        }
        let Some((index, _)) = best else { break };
        picked[index] = true;
        per_section_picked[candidates[index].section] += 1;
        for word in &candidates[index].words {
            if let Some(count) = frequency.get_mut(word.as_str()) {
                *count *= discount;
            }
        }
    }

    let mut summaries: Vec<SectionSummary> = Vec::new();
    for (index, candidate) in candidates.into_iter().enumerate() {
        if !picked[index] {
            continue;
        }
        let title = sections[candidate.section].title;
        match summaries.last_mut() {
            Some(summary) if summary.title == title => summary.sentences.push(candidate.text),
            _ => summaries.push(SectionSummary {
                title: title.to_owned(),
                sentences: vec![candidate.text],
            }),
        }
    }
    summaries
}

/// Splits plain text into sentences. Abbreviations (`Dr.`, `Sr.`,
/// `p. ej.`, initials), decimals (`3.5`, `1.000,25`) and ellipses do not
/// end a sentence; a line that continues in lower case is joined to the
/// one before it, so wrapped text does not fragment. Whitespace inside a
/// sentence is collapsed to single spaces.
#[must_use]
pub fn split_sentences(text: &str) -> Vec<String> {
    let mut sentences = Vec::new();
    for paragraph in paragraphs(text) {
        split_paragraph(&paragraph, &mut sentences);
    }
    sentences
}

/// One sentence that may be picked, with what its score needs.
struct Candidate {
    text: String,
    section: usize,
    /// Its place within its section, for the lead bias.
    position: usize,
    /// Significant words (folded, no stopwords), repeats kept.
    words: Vec<String>,
    /// Every word, significant or not: the fragment filter's measure.
    words_total: usize,
    figures: f64,
    names: f64,
}

impl Candidate {
    fn new(text: String, section: usize, position: usize) -> Self {
        let mut words = Vec::new();
        let mut words_total = 0;
        let mut figures = 0.0;
        let mut names = 0.0;
        for (index, token) in tokens(&text).into_iter().enumerate() {
            words_total += 1;
            if token.chars().any(|c| c.is_ascii_digit()) {
                figures += if is_year(&token) { 2.0 } else { 1.0 };
                continue;
            }
            let folded = fold(&token);
            if index > 0 && is_name(&token) && !is_stopword(&folded) {
                names += 1.0;
            }
            if folded.chars().count() >= 3 && !is_stopword(&folded) {
                words.push(folded);
            }
        }
        Self {
            text,
            section,
            position,
            words,
            words_total,
            figures,
            names,
        }
    }

    fn score(&self, frequency: &HashMap<&str, f64>, options: &Options) -> f64 {
        let density = if self.words.is_empty() {
            0.0
        } else {
            let sum: f64 = self
                .words
                .iter()
                .map(|word| frequency.get(word.as_str()).copied().unwrap_or(0.0))
                .sum();
            sum / count(self.words.len()).sqrt()
        };
        let lead = match self.position {
            0 => 1.0 + options.lead_bias,
            1 => 1.0 + options.lead_bias / 2.0,
            2 => 1.0 + options.lead_bias / 5.0,
            _ => 1.0,
        };
        density * lead + options.figure_weight * self.figures + options.name_weight * self.names
    }
}

/// A count as a float, saturating where a text cannot reach.
fn count(n: usize) -> f64 {
    f64::from(u32::try_from(n).unwrap_or(u32::MAX))
}

/// A four-digit year, the figure an article sentence most often turns on.
fn is_year(token: &str) -> bool {
    token.len() == 4
        && token.bytes().all(|b| b.is_ascii_digit())
        && token
            .parse::<u32>()
            .is_ok_and(|year| (1000..=2099).contains(&year))
}

/// A capitalised word or an acronym. The caller excludes the word that
/// opens the sentence, which is capitalised whatever it is.
fn is_name(token: &str) -> bool {
    let mut chars = token.chars();
    let Some(first) = chars.next() else {
        return false;
    };
    if !first.is_uppercase() {
        return false;
    }
    let rest: String = chars.collect();
    rest.chars().count() >= 2
        && (rest.chars().all(|c| !c.is_lowercase())
            || rest.chars().next().is_some_and(char::is_lowercase))
}

/// The words of a sentence: runs of alphanumerics, keeping a `.` or `,`
/// that sits between digits (`3.5`, `840.792`) inside its figure.
fn tokens(text: &str) -> Vec<String> {
    let chars: Vec<char> = text.chars().collect();
    let mut tokens = Vec::new();
    let mut current = String::new();
    for (index, &c) in chars.iter().enumerate() {
        let inside_figure = (c == '.' || c == ',')
            && index > 0
            && chars[index - 1].is_ascii_digit()
            && chars.get(index + 1).is_some_and(char::is_ascii_digit);
        if c.is_alphanumeric() || inside_figure {
            current.push(c);
        } else if !current.is_empty() {
            tokens.push(std::mem::take(&mut current));
        }
    }
    if !current.is_empty() {
        tokens.push(current);
    }
    tokens
}

/// Lower-cased with vowel accents folded, so `València`, `Valencia` and
/// `valencia` count as one word. `ñ` keeps its identity.
fn fold(word: &str) -> String {
    word.chars()
        .map(|c| match c.to_lowercase().next().unwrap_or(c) {
            'á' | 'à' | 'ä' | 'â' => 'a',
            'é' | 'è' | 'ë' | 'ê' => 'e',
            'í' | 'ì' | 'ï' | 'î' => 'i',
            'ó' | 'ò' | 'ö' | 'ô' => 'o',
            'ú' | 'ù' | 'ü' | 'û' => 'u',
            'ç' => 'c',
            other => other,
        })
        .collect()
}

/// Spanish and English stopwords, folded and sorted for binary search.
/// Dédalo's Luhn+ list, kept whole.
const STOPWORDS: &[&str] = &[
    "a", "about", "after", "al", "all", "also", "although", "an", "and", "any", "aquel", "aquella",
    "aquellas", "aquellos", "are", "as", "asi", "at", "aunque", "be", "been", "being", "both",
    "but", "by", "cada", "can", "como", "con", "contra", "could", "cual", "cuales", "cuando",
    "cuya", "cuyas", "cuyo", "cuyos", "de", "del", "desde", "did", "do", "does", "donde",
    "durante", "e", "each", "el", "en", "entre", "era", "eran", "es", "esa", "esas", "ese", "eso",
    "esos", "esta", "estaba", "estaban", "estan", "estar", "estas", "este", "esto", "estos", "few",
    "for", "from", "fue", "fueron", "ha", "haber", "habia", "habian", "hace", "hacer", "had",
    "has", "hasta", "have", "hay", "hicieron", "hizo", "how", "hubo", "in", "into", "is", "it",
    "its", "la", "las", "le", "les", "lo", "los", "mas", "may", "me", "mediante", "menos", "mi",
    "might", "mis", "misma", "mismas", "mismo", "mismos", "more", "most", "much", "mucha",
    "muchas", "mucho", "muchos", "must", "muy", "ni", "no", "nos", "nuestra", "nuestras",
    "nuestro", "nuestros", "o", "of", "on", "only", "or", "other", "otra", "otras", "otro",
    "otros", "over", "para", "pero", "poca", "pocas", "poco", "pocos", "por", "porque", "pues",
    "que", "quien", "quienes", "se", "segun", "ser", "shall", "should", "si", "sido", "sin",
    "sino", "so", "sobre", "some", "son", "su", "sus", "tambien", "tampoco", "tan", "tanta",
    "tanto", "than", "that", "the", "their", "them", "these", "they", "this", "those", "through",
    "to", "toda", "todas", "todo", "todos", "too", "tras", "tu", "tus", "u", "un", "una", "unas",
    "unos", "up", "very", "was", "were", "what", "when", "where", "which", "who", "whom", "why",
    "will", "with", "would", "y", "ya",
];

fn is_stopword(folded: &str) -> bool {
    STOPWORDS.binary_search(&folded).is_ok()
}

/// Abbreviations whose full stop does not end a sentence (folded).
const ABBREVIATIONS: &[&str] = &[
    "apdo", "art", "cap", "c", "ca", "d", "dna", "dr", "dra", "ee", "ej", "fig", "num", "p",
    "prof", "sr", "sra", "srta", "st", "uu", "vol", "vs",
];

/// Paragraphs: blank lines separate, and so does a line break after a
/// sentence end or before a capital; a lower-case continuation is joined.
fn paragraphs(text: &str) -> Vec<String> {
    let mut paragraphs: Vec<String> = Vec::new();
    for line in text.lines() {
        let line = line.trim();
        if line.is_empty() {
            continue;
        }
        let joins = paragraphs.last().is_some_and(|previous: &String| {
            !previous.ends_with(['.', '?', '!', '…', ':', ';'])
                && line.chars().next().is_some_and(char::is_lowercase)
        });
        if joins {
            if let Some(previous) = paragraphs.last_mut() {
                previous.push(' ');
                previous.push_str(line);
            }
        } else {
            paragraphs.push(line.to_owned());
        }
    }
    paragraphs
}

/// The sentences of one paragraph, appended to `out`.
fn split_paragraph(paragraph: &str, out: &mut Vec<String>) {
    let chars: Vec<(usize, char)> = paragraph.char_indices().collect();
    let mut start = 0;
    let mut index = 0;
    while index < chars.len() {
        let (at, c) = chars[index];
        if !matches!(c, '.' | '?' | '!' | '…') {
            index += 1;
            continue;
        }
        // An ellipsis is one mark, however it is written.
        let mut end = index;
        if c == '.' {
            while end + 1 < chars.len() && chars[end + 1].1 == '.' {
                end += 1;
            }
        }
        // Closing quotes and brackets belong to the sentence they close.
        let mut after = end + 1;
        while after < chars.len() && matches!(chars[after].1, '"' | '\'' | '»' | ')' | ']') {
            after += 1;
        }
        let next = chars[after..].iter().find(|(_, c)| !c.is_whitespace());
        let boundary = match next {
            None => true,
            Some((_, next_char)) => {
                let spaced = after < chars.len() && chars[after].1.is_whitespace();
                spaced
                    && (c != '.'
                        || end > index
                        || !(is_decimal(paragraph, at)
                            || is_abbreviation(paragraph, at)
                            || next_char.is_lowercase()))
            }
        };
        if boundary {
            let stop = if after < chars.len() {
                chars[after].0
            } else {
                paragraph.len()
            };
            push_sentence(out, &paragraph[start..stop]);
            start = stop;
            index = after;
        } else {
            index = end + 1;
        }
    }
    push_sentence(out, &paragraph[start..]);
}

fn push_sentence(out: &mut Vec<String>, raw: &str) {
    let sentence = raw.split_whitespace().collect::<Vec<_>>().join(" ");
    if !sentence.is_empty() {
        out.push(sentence);
    }
}

/// A full stop between digits: `3.5`, `840.792`.
fn is_decimal(text: &str, at: usize) -> bool {
    text[..at]
        .chars()
        .next_back()
        .is_some_and(|c| c.is_ascii_digit())
        && text[at + 1..]
            .chars()
            .next()
            .is_some_and(|c| c.is_ascii_digit())
}

/// A full stop closing an abbreviation or an initial: `Dr.`, `p. ej.`,
/// `J. R. R. Tolkien`.
fn is_abbreviation(text: &str, at: usize) -> bool {
    let word: String = text[..at]
        .chars()
        .rev()
        .take_while(|c| c.is_alphabetic())
        .collect::<String>()
        .chars()
        .rev()
        .collect();
    word.chars().count() == 1 && word.chars().next().is_some_and(char::is_uppercase)
        || ABBREVIATIONS.contains(&fold(&word).as_str())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn empty_and_short_text() {
        assert_eq!(summarize("", &Options::default()), Vec::<String>::new());
        assert_eq!(
            summarize("  \n ", &Options::default()),
            Vec::<String>::new()
        );
        assert_eq!(
            summarize("Hola mundo.", &Options::default()),
            ["Hola mundo."]
        );
        assert_eq!(
            summarize(
                "Uno dos tres cuatro. Cinco seis siete ocho.",
                &Options::new(0)
            ),
            Vec::<String>::new()
        );
    }

    #[test]
    fn figures_and_names_are_rewarded_not_excluded() {
        // Two sentences of equal word density; only one carries the data.
        // Luhn+ scored the figure-bearing one no higher (digits excluded);
        // Luhn++ must pick it.
        let text = "El río pasa por la ciudad y por el campo cercano siempre. \
                    El río creció en 1957 y Valencia perdió 81 vecinos aquel año. \
                    El campo cercano rodea la ciudad y el río la cruza despacio.";
        let picked = summarize(text, &Options::new(1));
        assert_eq!(picked.len(), 1);
        assert!(picked[0].contains("1957"), "{picked:?}");
        // With the weights off, the lead sentence wins again: the weights
        // are what made the difference.
        let plain = Options {
            figure_weight: 0.0,
            name_weight: 0.0,
            ..Options::new(1)
        };
        assert!(!summarize(text, &plain)[0].contains("1957"));
    }

    #[test]
    fn a_quota_per_section_covers_the_whole_article() {
        let sections = [
            Section {
                title: "Geografía",
                text: "El río Turia cruza la ciudad de Valencia hacia el mar. \
                       El río Turia riega la huerta de Valencia entera. \
                       La huerta rodea la ciudad y el río la alimenta.",
            },
            Section {
                title: "Historia",
                text: "La ciudad de Valencia fue fundada por Roma en 138 con 2000 colonos. \
                       Después fue capital de un reino propio durante siglos.",
            },
            Section {
                title: "Referencias",
                text: "Véase la bibliografía completa en la página de discusión.",
            },
        ];
        let summary = summarize_sections(&sections, 1, &Options::new(6));
        let titles: Vec<&str> = summary.iter().map(|s| s.title.as_str()).collect();
        assert_eq!(titles, ["Geografía", "Historia", "Referencias"]);
        assert!(summary.iter().all(|s| s.sentences.len() == 1));
        // The global cap is spent by score, not by order: with room for
        // one sentence the figure-bearing history sentence wins.
        let one = summarize_sections(&sections, 1, &Options::new(1));
        assert_eq!(one.len(), 1);
        assert_eq!(one[0].title, "Historia");
    }

    #[test]
    fn duplicates_are_picked_once() {
        let text = "El puerto de Valencia mueve contenedores cada día del año. \
                    El puerto de Valencia mueve contenedores cada día del año. \
                    La playa de la Malvarrosa recibe bañistas en verano siempre.";
        let picked = summarize(text, &Options::new(6));
        assert_eq!(picked.len(), 2, "{picked:?}");
    }

    #[test]
    fn segmentation_survives_abbreviations_and_decimals() {
        let text = "El Dr. Ferrer midió 3.5 metros, p. ej. en la huerta. \
                    J. R. R. Tolkien escribió sobre ríos. ¿Cuánto costó? \
                    Costó 1.000,25 euros en total.";
        assert_eq!(
            split_sentences(text),
            [
                "El Dr. Ferrer midió 3.5 metros, p. ej. en la huerta.",
                "J. R. R. Tolkien escribió sobre ríos.",
                "¿Cuánto costó?",
                "Costó 1.000,25 euros en total.",
            ]
        );
    }

    #[test]
    fn wrapped_lines_join_and_paragraphs_separate() {
        let text = "Una frase partida en dos\nlíneas sigue aquí mismo.\n\
                    Otra frase del párrafo siguiente empieza ya.";
        assert_eq!(
            split_sentences(text),
            [
                "Una frase partida en dos líneas sigue aquí mismo.",
                "Otra frase del párrafo siguiente empieza ya.",
            ]
        );
    }

    #[test]
    fn the_summary_keeps_the_original_order() {
        let text = "Primera frase sobre el puerto y los barcos del puerto. \
                    Segunda frase sobre la huerta y el río de la huerta. \
                    Tercera frase sobre el puerto, los barcos y la huerta.";
        let picked = summarize(text, &Options::new(2));
        let positions: Vec<usize> = picked
            .iter()
            .map(|s| text.find(s.as_str()).unwrap())
            .collect();
        assert!(positions.windows(2).all(|w| w[0] < w[1]), "{picked:?}");
    }

    #[test]
    fn stopwords_are_sorted_for_binary_search() {
        let mut sorted = STOPWORDS.to_vec();
        sorted.sort_unstable();
        sorted.dedup();
        assert_eq!(sorted, STOPWORDS);
    }
}
